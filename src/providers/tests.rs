use super::{
    catalog::{crypto_rows, stocks},
    icons::ICON_SIDE,
    quotes::{confirmed_loss, dex_reject},
};
#[test]
fn exact_stock_address_and_spot_pairs() {
    let mut pair = serde_json::json!({"chainId":"solana","baseToken":{"symbol":"AAPLx","address":"So11111111111111111111111111111111111111112"},"priceUsd":"3","liquidity":{"usd":1000}});
    assert!(stocks(&serde_json::json!([pair])).is_empty());
    pair["baseToken"]["address"] = Value::from(STOCKS[0].0);
    let mut deep = pair.clone();
    deep["liquidity"]["usd"] = Value::from(2000);
    assert_eq!(stocks(&serde_json::json!([pair, deep]))[0].liquidity, 2000.);
    let doc = serde_json::json!({"result":{"XXBTZUSD":{"c":["150"],"o":"100","v":["0","10"],"p":["0","120"]},"SOLUSD":{}}});
    let rows = crypto_rows(&doc);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].mint, "kraken:XBTUSD");
    assert_eq!(rows[0].change, 50.);
    assert_eq!(rows[0].liquidity, 12.);
}
use super::*;

#[test]
fn provider_spaces_requests_and_backs_off() {
    let p = Provider::spaced("test", Duration::from_millis(500));
    let a = p.reserve(Duration::ZERO).unwrap();
    // The slot is taken, so an impatient caller is refused and a patient one queues.
    assert!(p.reserve(Duration::ZERO).is_none());
    let b = p.reserve(Duration::from_secs(1)).unwrap();
    assert!(b >= a + Duration::from_millis(500));
    // A short Retry-After still yields at least the 10 s local pause, then doubles.
    assert_eq!(p.backoff(Some(1)), 10);
    assert!(p.reserve(Duration::from_secs(60)).is_none());
    assert_eq!(p.backoff(Some(1)), 20);
    assert_eq!(p.backoff(Some(300)), 300);
    p.succeeded();
    assert_eq!(p.backoff(None), 60);
}

#[test]
fn dex_rejection_reasons() {
    let mint = "Mint1111111111111111111111111111111111111111";
    let pair = |liq: serde_json::Value| {
        serde_json::json!([{"chainId":"solana","baseToken":{"address":mint},
            "priceUsd":"1.5","liquidity":liq}])
    };
    assert_eq!(dex_reject(&Value::Null, mint), "no_response");
    assert_eq!(dex_reject(&serde_json::json!([]), mint), "no_pairs");
    assert_eq!(
        dex_reject(&pair(serde_json::json!({"usd":0.0})), mint),
        "liquidity_zero"
    );
    assert_eq!(
        dex_reject(&pair(serde_json::json!({})), mint),
        "liquidity_missing"
    );
    let other = serde_json::json!([{"chainId":"solana","baseToken":{"address":"x"}}]);
    assert_eq!(dex_reject(&other, mint), "no_matching_pair");
}

#[test]
fn zero_quote_requires_corroboration() {
    let empty = serde_json::json!([]);
    let gecko = serde_json::json!({"data":[]});
    assert!(confirmed_loss("asset", &empty, &gecko).is_some());
    assert!(confirmed_loss("asset", &Value::Null, &gecko).is_none());
    assert!(confirmed_loss("asset", &empty, &Value::Null).is_none());
    let mut pair = serde_json::json!([{"chainId":"solana","baseToken":{"address":"asset"}}]);
    assert!(confirmed_loss("asset", &pair, &gecko).is_none());
    pair[0]["liquidity"] = serde_json::json!({"usd":0});
    assert!(confirmed_loss("asset", &pair, &gecko).is_some());
    assert!(confirmed_loss("other", &pair, &gecko).is_none());
}
#[test]
#[ignore = "public market categories"]
fn live_discovery() {
    runtime().block_on(async {
        let m = Market::new();
        for sort in [0, 1, 2] {
            let rows = m.memes(sort).await;
            println!("sort={sort} rows={}", rows.len());
            assert!(!rows.is_empty());
        }
        let (rows, counts) = m.holder_rows().await;
        println!("ranked {} Pump.fun tokens", rows.len());
        assert!(!rows.is_empty());
        assert!(rows
            .windows(2)
            .all(|ab| counts[&ab[0].mint] >= counts[&ab[1].mint]));
    });
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[test]
#[ignore = "queries public providers"]
fn live_market() {
    runtime().block_on(async {
        let market = Market::new();
        assert!(market.quote("invalid/mint").await.is_none());
        let listed = market.list().await;
        let deepest = listed
            .iter()
            .filter(|coin| coin.liquidity > 0.0)
            .max_by(|a, b| a.liquidity.total_cmp(&b.liquidity))
            .expect("the market list has no token with reported liquidity");
        let focused = market.quote(&deepest.mint).await.expect("missing live quote");
        let spot = market.sol_usd().await;
        println!(
            "Tokens: {}. {} price: ${}, market cap: ${}, 24h change: {}%, liquidity: ${}. SOL/USD: ${}.",
            listed.len(), focused.symbol, focused.price, focused.cap, focused.change,
            focused.liquidity, spot
        );
        assert_eq!(focused.mint, deepest.mint);
        assert!(focused.price > 0.0 && focused.liquidity > 0.0 && spot > 0.0);
    });
}

#[test]
#[ignore = "queries the public icon CDN"]
fn live_icon() {
    runtime().block_on(async {
        let market = Market::new();
        assert!(market.icon("invalid/mint").await.is_empty());
        let pixels = market
            .icon("6mfa9HkjJAKo3nBWhyffauGRXw5G1ayAVfyerL96pump")
            .await;
        assert_eq!(pixels.len(), (ICON_SIDE * ICON_SIDE * 4) as usize);
        let mut colored = false;
        for pixel in pixels.chunks_exact(4) {
            let color = pixel[0].max(pixel[1]).max(pixel[2]);
            assert!(color <= pixel[3], "icon must be premultiplied BGRA");
            colored |= color != 0;
        }
        assert!(colored);
        println!("Decoded a live 48x48 premultiplied BGRA token icon.");
    });
}

#[test]
fn wallet_pair_is_quote_only_and_stocks_fit_one_batch() {
    assert!(!CRYPTO.iter().any(|row| row.0 == "SOLUSD"));
    let doc = serde_json::json!({"result":{"SOLUSD":{"c":["100"],"o":"99","v":["0","10"],"p":["0","100"]}}});
    assert_eq!(crypto_rows(&doc)[0].mint, "kraken:SOLUSD");
    let mut ids = std::collections::BTreeSet::new();
    let mut symbols = std::collections::BTreeSet::new();
    assert!(STOCKS.len() <= 30);
    for &(mint, symbol, _, path) in STOCKS {
        assert!(valid_mint(mint) && ids.insert(mint));
        assert!(symbols.insert(symbol) && path.ends_with(&format!("_{symbol}.png")));
    }
}
