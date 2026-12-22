use super::{stock, Coin, Value};
pub(super) fn best_pair<'a>(pairs: &'a Value, mint: &str) -> Option<&'a Value> {
    let priority =
        |p: &Value| !stock(mint) && matches!(string(&p["dexId"]), "pumpfun" | "pumpswap");
    let liquidity = |p: &Value| number(&p["liquidity"]["usd"]);
    array(pairs)
        .iter()
        .filter(|p| {
            string(&p["chainId"]) == "solana"
                && string(&p["baseToken"]["address"]) == mint
                && number(&p["priceUsd"]) > 0.
        })
        .max_by(|a, b| {
            (liquidity(a) > 0., priority(a))
                .cmp(&(liquidity(b) > 0., priority(b)))
                .then_with(|| liquidity(a).total_cmp(&liquidity(b)))
        })
}

pub(super) fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

pub(super) fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

pub(super) fn number(value: &Value) -> f64 {
    value
        .as_f64()
        .or_else(|| {
            let text = value.as_str()?;
            if text.starts_with('+') {
                return None;
            }
            text.parse().ok()
        })
        .filter(|value| value.is_finite())
        .unwrap_or_default()
}

pub(super) fn valid_mint(mint: &str) -> bool {
    const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    (32..=44).contains(&mint.len()) && mint.bytes().all(|b| BASE58.contains(&b))
}

pub(super) fn dex_coin(pair: &Value) -> Option<Coin> {
    let token = &pair["baseToken"];
    let mint = string(&token["address"]);
    let price = number(&pair["priceUsd"]);
    if pair["chainId"].as_str() != Some("solana") || !valid_mint(mint) || price <= 0.0 {
        return None;
    }
    Some(Coin {
        mint: mint.to_owned(),
        symbol: string(&token["symbol"]).to_owned(),
        name: string(&token["name"]).to_owned(),
        price,
        cap: number(&pair["marketCap"]),
        change: number(&pair["priceChange"]["h24"]),
        liquidity: number(&pair["liquidity"]["usd"]),
    })
}

pub(super) fn upsert(coins: &mut Vec<Coin>, coin: Coin) {
    if let Some(existing) = coins.iter_mut().find(|existing| existing.mint == coin.mint) {
        if coin.liquidity > existing.liquidity {
            *existing = coin;
        }
    } else {
        coins.push(coin);
    }
}
