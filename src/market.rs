#[path = "charts.rs"]
mod charts;
use crate::Coin;
use image::{imageops, ImageFormat, ImageReader, Limits, RgbaImage};
use reqwest::{header, redirect, Client, StatusCode};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const JSON_LIMIT: usize = 2 * 1024 * 1024;
const ICON_LIMIT: usize = 256 * 1024;
const ICON_SIDE: u32 = 48;
const ICON_MAX_DIMENSION: u32 = 2048;
const CDN: &str = "https://cdn.dexscreener.com";

// Solana addresses from the issuer's public catalog at https://xstocks.com/.
// Never match a stock by ticker alone.
pub(crate) const STOCKS: &[(&str, &str, &str, &str)] = &[
    (
        "XsbEhLAtcf6HdfpFZ5xEMdqW8nfAvcsP5bdudRLJzJp",
        "AAPLx",
        "Apple",
        "/655f3efc4be468487052e35a/6ab5589b93cedf3d16c0ef20_AAPLx.png",
    ),
    (
        "Xsc9qvGR1efVDFGLrVsmkzv3qi45LTBjeUKSPmx9qEh",
        "NVDAx",
        "NVIDIA",
        "/655f3efc4be468487052e35a/6b0d89c0ff19aa1c81113559_6aa0128df63915dbafacef5d_NVDAx.png",
    ),
    (
        "XspzcW1PRtgf6Wj92HCiZdjzKCyFekVD8P5Ueh3dRMX",
        "MSFTx",
        "Microsoft",
        "/655f3efc4be468487052e35a/6ab558d108ccb83892f04dd4_MSFTx.png",
    ),
    (
        "Xs3eBt7uRfJX8QUs4suhyU8p2M6DoUDrJyWBa8LLZsg",
        "AMZNx",
        "Amazon",
        "/655f3efc4be468487052e35a/6ab558976c6d48ef43e5873d_AMZNx.png",
    ),
    (
        "XsDoVfqeBukxuZHWhdvWHBhgEHjGNst4MLodqsJHzoB",
        "TSLAx",
        "Tesla",
        "/655f3efc4be468487052e35a/6ab558f9a5d8bb1d73db841b_TSLAx.png",
    ),
    (
        "Xsa62P5mvPszXL1krVUnU5ar38bBSVcWAB6fmPCo5Zu",
        "METAx",
        "Meta",
        "/655f3efc4be468487052e35a/6ab558ceb4764fb9c5716579_METAx.png",
    ),
    (
        "XsEH7wWfJJu2ZT3UCFeVfALnVA6CP5ur7Ee11KmzVpL",
        "NFLXx",
        "Netflix",
        "/655f3efc4be468487052e35a/6ab558d370521ca672ea6868_NFLXx.png",
    ),
    (
        "Xs7ZdzSHLU9ftNJsii5fCeJhoRWSC32SQGzGQtePxNu",
        "COINx",
        "Coinbase",
        "/655f3efc4be468487052e35a/6ab558adbc3408d91827ce28_COINx.png",
    ),
    (
        "XsvNBAYkrDRNhA7wPHQfX3ZUXZyZLdnCQDfHZ56bzpg",
        "HOODx",
        "Robinhood",
        "/655f3efc4be468487052e35a/6ab558e1606fb61b38d65df0_HOODx.png",
    ),
    (
        "XsqE9cRRpzxcGKDXj1BJ7Xmg4GRhZoyY1KpmGSxAWT2",
        "MCDx",
        "McDonald's",
        "/655f3efc4be468487052e35a/6ab558cbdf8f9a227ece17fe_MCDx.png",
    ),
];
pub const CRYPTO: &[(&str, &str, &str, &str)] = &[
    ("XBTUSD", "XXBTZUSD", "BTC", "Bitcoin"),
    ("ETHUSD", "XETHZUSD", "ETH", "Ethereum"),
    ("SOLUSD", "SOLUSD", "SOL", "Solana"),
    ("XRPUSD", "XXRPZUSD", "XRP", "XRP"),
    ("ADAUSD", "ADAUSD", "ADA", "Cardano"),
    ("AVAXUSD", "AVAXUSD", "AVAX", "Avalanche"),
    ("LINKUSD", "LINKUSD", "LINK", "Chainlink"),
    ("DOTUSD", "DOTUSD", "DOT", "Polkadot"),
    ("LTCUSD", "XLTCZUSD", "LTC", "Litecoin"),
];
pub fn stock(id: &str) -> bool {
    STOCKS.iter().any(|a| a.0 == id)
}
pub fn spot(id: &str) -> bool {
    id.starts_with("kraken:")
}
fn crypto_rows(doc: &Value) -> Vec<Coin> {
    CRYPTO
        .iter()
        .filter_map(|&(pair, key, symbol, name)| {
            let item = &doc["result"][key];
            let price = number(&item["c"][0]);
            let open = number(&item["o"]);
            let volume = number(&item["v"][1]) * number(&item["p"][1]);
            if price <= 0. || open <= 0. || volume <= 0. || !volume.is_finite() {
                return None;
            }
            Some(Coin {
                mint: format!("kraken:{pair}"),
                symbol: symbol.into(),
                name: name.into(),
                price,
                change: 100. * (price / open - 1.),
                cap: 0.,
                liquidity: volume * 0.01,
            })
        })
        .collect()
}
fn stocks(doc: &Value) -> Vec<Coin> {
    STOCKS
        .iter()
        .filter_map(|&(mint, symbol, name, _)| {
            let mut c = array(doc)
                .iter()
                .filter_map(dex_coin)
                .filter(|c| c.mint == mint && c.liquidity > 0.)
                .max_by(|a, b| a.liquidity.total_cmp(&b.liquidity))?;
            c.name = name.into();
            c.symbol = symbol.into();
            Some(c)
        })
        .collect()
}
impl Market {
    async fn crypto(&self, pairs: &str) -> Vec<Coin> {
        crypto_rows(
            &self
                .get(&self.kraken, &format!("/0/public/Ticker?pair={pairs}"))
                .await,
        )
    }
    pub async fn section(&self, section: usize) -> Vec<Coin> {
        match section {
            1 => {
                self.crypto(&CRYPTO.iter().map(|a| a.0).collect::<Vec<_>>().join(","))
                    .await
            }
            2 => {
                let ids = STOCKS.iter().map(|a| a.0).collect::<Vec<_>>().join(",");
                stocks(
                    &self
                        .get(&self.dex, &format!("/tokens/v1/solana/{ids}"))
                        .await,
                )
            }
            _ => self.list().await,
        }
    }
}

// How long a caller is willing to queue for a provider slot before giving up.
const PATIENCE: Duration = Duration::from_secs(3);

struct Provider {
    origin: &'static str,
    // Cooldown after HTTP 429.
    retry_at: Mutex<Instant>,
    // Earliest start of the next request. Requests reserve a slot here, so the
    // quote, chart and list workers cannot fire at the same moment.
    next_at: Mutex<Instant>,
    // Minimum spacing between request starts (zero = unlimited).
    gap: Duration,
    // Consecutive 429s. Reset by a successful response.
    strikes: AtomicU32,
}

impl Provider {
    fn new(origin: &'static str) -> Self {
        Self::spaced(origin, Duration::ZERO)
    }

    fn spaced(origin: &'static str, gap: Duration) -> Self {
        Self {
            origin,
            retry_at: Mutex::new(Instant::now()),
            next_at: Mutex::new(Instant::now()),
            gap,
            strikes: AtomicU32::new(0),
        }
    }

    fn ready(&self) -> bool {
        Instant::now() >= *self.retry_at.lock().unwrap()
    }

    // Reserve the next request slot. None means the provider is cooling down or
    // the slot is further away than `patience`. Callers treat None as "no data".
    fn reserve(&self, patience: Duration) -> Option<Instant> {
        let now = Instant::now();
        if now < *self.retry_at.lock().unwrap() {
            return None;
        }
        let mut next = self.next_at.lock().unwrap();
        let start = (*next).max(now);
        if start - now > patience {
            return None;
        }
        *next = start + self.gap;
        Some(start)
    }

    fn succeeded(&self) {
        self.strikes.store(0, Ordering::Relaxed);
    }

    fn throttle(&self, retry_after: Option<&header::HeaderValue>, what: &str) {
        let header = retry_after
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                value.parse::<u64>().ok().or_else(|| {
                    let delay = httpdate::parse_http_date(value)
                        .ok()?
                        .duration_since(SystemTime::now())
                        .ok()?;
                    Some(delay.as_secs() + u64::from(delay.subsec_nanos() != 0))
                })
            });
        let delay = self.backoff(header);
        diag!(
            "throttle origin={} what={what} header={header:?} pause_s={delay}",
            self.origin
        );
    }

    // A short or missing Retry-After must not turn into a retry loop: pause for
    // the larger of the header and a local 10, 20, 40, 80, 120 s ladder.
    fn backoff(&self, header: Option<u64>) -> u64 {
        let strikes = self.strikes.fetch_add(1, Ordering::Relaxed).min(5);
        let local = (10u64 << strikes.min(4)).min(120);
        let delay = header.unwrap_or(60).max(local).clamp(1, 3600);
        let until = Instant::now() + Duration::from_secs(delay);
        let mut retry_at = self.retry_at.lock().unwrap();
        *retry_at = (*retry_at).max(until);
        delay
    }
}

struct HttpTrace<'a> {
    origin: &'a str,
    #[cfg(test)]
    path: &'a str,
    started: Instant,
    status: u16,
    complete: bool,
    bytes: usize,
}

impl Drop for HttpTrace<'_> {
    fn drop(&mut self) {
        diag!(
            "http origin={} status={} complete={} bytes={} ms={:.2}",
            self.origin,
            self.status,
            self.complete,
            self.bytes,
            self.started.elapsed().as_secs_f64() * 1000.0
        );
        #[cfg(test)]
        eprintln!(
            "HTTP {}{} status={} complete={} bytes={} elapsed={:?}",
            self.origin,
            self.path,
            self.status,
            self.complete,
            self.bytes,
            self.started.elapsed()
        );
    }
}

enum Download {
    Body(Vec<u8>),
    Redirect(String),
}

pub struct Market {
    client: Option<Client>,
    pools: Mutex<BTreeMap<String, String>>,
    // Short-lived GeckoTerminal token documents, keyed by mint.
    gecko_docs: Mutex<BTreeMap<String, (Instant, Value)>>,
    dex: Provider,
    jupiter: Provider,
    gecko: Provider,
    coinbase: Provider,
    kraken: Provider,
    coingecko: Provider,
    stock_icons: Provider,
    cdn: Provider,
}

impl Market {
    pub fn new() -> Self {
        let client = Client::builder()
            .use_native_tls()
            .https_only(true)
            .redirect(redirect::Policy::none())
            .user_agent("PumpDump/1.0")
            .connect_timeout(Duration::from_millis(2500))
            .read_timeout(Duration::from_millis(2500))
            .timeout(Duration::from_secs(5))
            .build()
            .ok();
        Self {
            client,
            pools: Mutex::default(),
            gecko_docs: Mutex::default(),
            jupiter: Provider::spaced("https://api.jup.ag", Duration::from_millis(2100)),
            dex: Provider::new("https://api.dexscreener.com"),
            gecko: Provider::spaced("https://api.geckoterminal.com", Duration::from_millis(2200)),
            coinbase: Provider::new("https://api.coinbase.com"),
            kraken: Provider::new("https://api.kraken.com"),
            coingecko: Provider::new("https://api.coingecko.com"),
            stock_icons: Provider::new("https://cdn.prod.website-files.com"),
            cdn: Provider::new(CDN),
        }
    }

    async fn download(
        &self,
        provider: &Provider,
        path: &str,
        accept: &str,
        limit: usize,
        patience: Duration,
    ) -> Option<Download> {
        let client = self.client.as_ref()?;
        let start = provider.reserve(patience)?;
        let wait = start.saturating_duration_since(Instant::now());
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
        let mut trace = HttpTrace {
            origin: provider.origin,
            #[cfg(test)]
            path,
            started: Instant::now(),
            status: 0,
            complete: false,
            bytes: 0,
        };
        let request = client
            .get(format!("{}{path}", provider.origin))
            .header(header::ACCEPT, accept);
        // Reusing the ticker connection can stall the next focused quote.
        let request = if std::ptr::eq(provider, &self.kraken) {
            request.header(header::CONNECTION, "close")
        } else {
            request
        };
        let mut response = request
            .send()
            .await
            .inspect_err(|e| {
                diag!(
                    "http.error timeout={} connect={}",
                    e.is_timeout(),
                    e.is_connect()
                );
                #[cfg(test)]
                eprintln!("{e:?}");
            })
            .ok()?;
        let status = response.status();
        {
            trace.status = status.as_u16();
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            let what = path.split('?').next().unwrap_or_default();
            provider.throttle(
                response.headers().get(header::RETRY_AFTER),
                &what[..what.len().min(64)],
            );
        }
        if status == StatusCode::OK {
            provider.succeeded();
        }
        if status.is_redirection() {
            let location = response.headers().get(header::LOCATION)?.to_str().ok()?;
            return (location.len() < 512).then(|| Download::Redirect(location.to_owned()));
        }
        if status != StatusCode::OK || response.content_length().is_some_and(|n| n > limit as u64) {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if chunk.len() > limit - body.len() {
                return None;
            }
            body.extend_from_slice(&chunk);
        }
        {
            trace.complete = true;
            trace.bytes = body.len();
        }
        Some(Download::Body(body))
    }

    async fn get(&self, provider: &Provider, path: &str) -> Value {
        self.get_within(provider, path, PATIENCE).await
    }

    async fn get_within(&self, provider: &Provider, path: &str, patience: Duration) -> Value {
        if let Some(Download::Body(body)) = self
            .download(provider, path, "application/json", JSON_LIMIT, patience)
            .await
        {
            serde_json::from_slice(&body).unwrap_or_default()
        } else {
            Value::Null
        }
    }

    fn remember_pool(&self, mint: &str, pool: &str) {
        if !valid_mint(pool) {
            return;
        }
        let mut pools = self.pools.lock().unwrap();
        if pools.len() >= 256 {
            pools.clear()
        }
        pools.insert(mint.into(), pool.into());
    }

    async fn dex_list(
        &self,
        exchange: &str,
        ranks: &mut BTreeMap<String, f64>,
        sort: usize,
    ) -> Vec<Coin> {
        let document = self
            .get(&self.dex, &format!("/latest/dex/search?q={exchange}"))
            .await;
        let mut coins = Vec::new();
        for pair in array(&document["pairs"]) {
            if pair["dexId"].as_str() != Some(exchange) {
                continue;
            }
            if let Some(coin) = dex_coin(pair) {
                // PumpSwap permits pools for tokens from other launchpads.
                if exchange != "pumpswap" || coin.mint.ends_with("pump") {
                    let score = if sort == 2 {
                        number(&pair["pairCreatedAt"])
                    } else {
                        number(&pair["volume"]["m5"])
                    };
                    let rank = ranks.entry(coin.mint.clone()).or_default();
                    *rank = rank.max(score);
                    upsert(&mut coins, coin);
                }
            }
        }
        coins
    }

    async fn gecko_pools(&self, path: &str, mint: Option<&str>) -> Vec<Coin> {
        let document = self
            .get(&self.gecko, &format!("{path}?include=base_token"))
            .await;
        self.gecko_rows(&document, mint)
    }

    fn gecko_rows(&self, document: &Value, mint: Option<&str>) -> Vec<Coin> {
        let tokens = array(&document["included"]);
        let mut coins = Vec::new();
        for pool in array(&document["data"]) {
            let relationships = &pool["relationships"];
            let Some(id) = relationships["base_token"]["data"]["id"].as_str() else {
                continue;
            };
            let exchange = string(&relationships["dex"]["data"]["id"]);
            if !matches!(exchange, "pump-fun" | "pumpswap") {
                continue;
            }
            let Some(token) = tokens.iter().find(|token| token["id"].as_str() == Some(id)) else {
                continue;
            };
            let token = &token["attributes"];
            let address = string(&token["address"]);
            if !valid_mint(address)
                || mint.is_some_and(|mint| address != mint)
                || (mint.is_none() && exchange == "pumpswap" && !address.ends_with("pump"))
            {
                continue;
            }
            let pool = &pool["attributes"];
            let price = number(&pool["base_token_price_usd"]);
            if price > 0.0 {
                if coins
                    .iter()
                    .find(|c: &&Coin| c.mint == address)
                    .is_none_or(|c| c.liquidity < number(&pool["reserve_in_usd"]))
                {
                    self.remember_pool(address, string(&pool["address"]));
                }
                upsert(
                    &mut coins,
                    Coin {
                        mint: address.to_owned(),
                        symbol: string(&token["symbol"]).to_owned(),
                        name: string(&token["name"]).to_owned(),
                        price,
                        cap: number(&pool["market_cap_usd"]),
                        change: number(&pool["price_change_percentage"]["h24"]),
                        liquidity: number(&pool["reserve_in_usd"]),
                    },
                );
            }
        }
        coins
    }

    pub async fn list(&self) -> Vec<Coin> {
        self.memes(0).await
    }

    // Holder ranking is scoped to the Pump.fun subset of the 24h trending sample.
    pub async fn holder_rows(&self) -> (Vec<Coin>, BTreeMap<String, u64>) {
        let doc = self
            .get(&self.jupiter, "/tokens/v2/toptrending/24h?limit=100")
            .await;
        let mut rows = Vec::new();
        let mut counts = BTreeMap::new();
        for token in array(&doc) {
            let address = string(&token["id"]);
            let price = number(&token["usdPrice"]);
            let Some(count) = token["holderCount"].as_u64() else {
                continue;
            };
            if !valid_mint(address)
                || string(&token["launchpad"]) != "pump.fun"
                || price <= 0.
                || string(&token["symbol"]).is_empty()
            {
                continue;
            }
            counts.insert(address.to_owned(), count);
            self.remember_pool(address, string(&token["graduatedPool"]));
            upsert(
                &mut rows,
                Coin {
                    mint: address.into(),
                    symbol: string(&token["symbol"]).into(),
                    name: string(&token["name"]).into(),
                    price,
                    cap: number(&token["mcap"]),
                    change: number(&token["stats24h"]["priceChange"]),
                    liquidity: number(&token["liquidity"]),
                },
            );
        }
        rows.sort_by_key(|row| std::cmp::Reverse(counts[&row.mint]));
        (rows, counts)
    }

    pub async fn memes(&self, sort: usize) -> Vec<Coin> {
        if sort == 3 {
            return self.holder_rows().await.0;
        }
        if matches!(sort, 0 | 2) {
            let category = if sort == 0 {
                "trending_pools"
            } else {
                "new_pools"
            };
            let rows = self
                .gecko_pools(&format!("/api/v2/networks/solana/{category}"), None)
                .await;
            if !rows.is_empty() {
                return rows;
            }
        }
        let mut ranks = BTreeMap::new();
        const DEX_PATH: &str = "/api/v2/networks/solana/dexes";
        let mut coins = self.dex_list("pumpfun", &mut ranks, sort).await;
        let mut migrated = self.dex_list("pumpswap", &mut ranks, sort).await;
        if coins.is_empty() {
            coins = self
                .gecko_pools(&format!("{DEX_PATH}/pump-fun/pools"), None)
                .await;
        }
        if migrated.is_empty() {
            migrated = self
                .gecko_pools(&format!("{DEX_PATH}/pumpswap/pools"), None)
                .await;
        }
        for coin in migrated {
            upsert(&mut coins, coin);
        }
        let score = |c: &Coin| match sort {
            1 => c.change.abs(),
            _ => ranks.get(&c.mint).copied().unwrap_or_default(),
        };
        coins.sort_by(|a, b| score(b).total_cmp(&score(a)));
        coins
    }

    pub async fn quote(&self, mint: &str) -> Option<Coin> {
        self.quote_with(mint, false).await
    }

    // Order fills never reuse a cached GeckoTerminal document.
    pub async fn quote_fresh(&self, mint: &str) -> Option<Coin> {
        self.quote_with(mint, true).await
    }

    async fn gecko_doc(&self, mint: &str, fresh: bool) -> Value {
        const TTL: Duration = Duration::from_secs(8);
        if !fresh {
            if let Some((at, doc)) = self.gecko_docs.lock().unwrap().get(mint) {
                if at.elapsed() < TTL {
                    return doc.clone();
                }
            }
        }
        let doc = self
            .get_within(
                &self.gecko,
                &format!("/api/v2/networks/solana/tokens/{mint}/pools?include=base_token"),
                if fresh {
                    Duration::from_secs(6)
                } else {
                    PATIENCE
                },
            )
            .await;
        if !doc.is_null() {
            let mut docs = self.gecko_docs.lock().unwrap();
            docs.retain(|_, (at, _)| at.elapsed() < TTL);
            docs.insert(mint.to_owned(), (Instant::now(), doc.clone()));
        }
        doc
    }

    async fn quote_with(&self, mint: &str, fresh: bool) -> Option<Coin> {
        if let Some(pair) = mint.strip_prefix("kraken:") {
            if !CRYPTO.iter().any(|a| a.0 == pair) {
                return None;
            }
            return self.crypto(pair).await.into_iter().find(|c| c.mint == mint);
        }
        if !valid_mint(mint) {
            return None;
        }
        let pairs = self
            .get(&self.dex, &format!("/tokens/v1/solana/{mint}"))
            .await;
        let pair = best_pair(&pairs, mint);
        if let Some(pair) = pair {
            self.remember_pool(mint, string(&pair["pairAddress"]));
        }
        if stock(mint) {
            if let Some(c) = stocks(&pairs).into_iter().find(|c| c.mint == mint) {
                return Some(c);
            }
        } else if let Some(c) = pair.and_then(dex_coin).filter(|c| c.liquidity > 0.) {
            return Some(c);
        }
        diag!(
            "quote.dex_reject reason={} stock={}",
            dex_reject(&pairs, mint),
            stock(mint) as u8
        );
        let doc = self.gecko_doc(mint, fresh).await;
        if stock(mint) {
            return confirmed_loss(mint, &pairs, &doc);
        }
        let quote = self
            .gecko_rows(&doc, Some(mint))
            .into_iter()
            .find(|c| c.liquidity > 0.);
        quote.or_else(|| confirmed_loss(mint, &pairs, &doc))
    }

    pub async fn sol_usd(&self) -> f64 {
        let spot = self.get(&self.coinbase, "/v2/prices/SOL-USD/spot").await;
        let price = number(&spot["data"]["amount"]);
        if price > 0.0 {
            return price;
        }

        let ticker = self.get(&self.kraken, "/0/public/Ticker?pair=SOLUSD").await;
        let price = number(&ticker["result"]["SOLUSD"]["c"][0]);
        if price > 0.0 {
            return price;
        }

        let simple = self
            .get(
                &self.coingecko,
                "/api/v3/simple/price?ids=solana&vs_currencies=usd",
            )
            .await;
        number(&simple["solana"]["usd"]).max(0.0)
    }

    pub async fn icon(&self, mint: &str) -> Vec<u8> {
        if !valid_mint(mint) {
            return Vec::new();
        }
        const ACCEPT: &str = "image/png, image/jpeg, image/webp";
        if let Some(row) = STOCKS.iter().find(|row| row.0 == mint) {
            return match self
                .download(&self.stock_icons, row.3, ACCEPT, ICON_LIMIT, PATIENCE)
                .await
            {
                Some(Download::Body(data)) => decode_icon(&data).unwrap_or_default(),
                _ => Vec::new(),
            };
        }
        let path = format!("/tokens/solana/{mint}.png?format=png");
        let downloaded = self
            .download(&self.cdn, &path, ACCEPT, ICON_LIMIT, PATIENCE)
            .await;
        let downloaded = match downloaded {
            Some(Download::Redirect(location)) => {
                let allowed =
                    b"/?-_=&0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
                let path = location.strip_prefix(CDN).filter(|path| {
                    path.starts_with("/cms/images/") && path.bytes().all(|b| allowed.contains(&b))
                });
                match path {
                    Some(path) => {
                        self.download(&self.cdn, path, ACCEPT, ICON_LIMIT, PATIENCE)
                            .await
                    }
                    None => None,
                }
            }
            other => other,
        };
        match downloaded {
            Some(Download::Body(encoded)) => decode_icon(&encoded).unwrap_or_default(),
            _ => Vec::new(),
        }
    }
}

fn best_pair<'a>(pairs: &'a Value, mint: &str) -> Option<&'a Value> {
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

// Why the DEX Screener answer was not enough. Only written to the local log.
fn dex_reject(pairs: &Value, mint: &str) -> &'static str {
    let Some(list) = pairs.as_array() else {
        return "no_response";
    };
    let own: Vec<&Value> = list
        .iter()
        .filter(|p| string(&p["chainId"]) == "solana" && string(&p["baseToken"]["address"]) == mint)
        .collect();
    if list.is_empty() {
        "no_pairs"
    } else if own.is_empty() {
        "no_matching_pair"
    } else if !own.iter().any(|p| number(&p["priceUsd"]) > 0.) {
        "no_price"
    } else if own
        .iter()
        .any(|p| number(&p["priceUsd"]) > 0. && p["liquidity"]["usd"].is_null())
    {
        "liquidity_missing"
    } else {
        "liquidity_zero"
    }
}

// Never convert a network error, malformed data or a missing liquidity field into a loss.
fn confirmed_loss(mint: &str, pairs: &Value, doc: &Value) -> Option<Coin> {
    let dex_empty = pairs.as_array()?.iter().all(|p| {
        string(&p["chainId"]) == "solana"
            && string(&p["baseToken"]["address"]) == mint
            && p["liquidity"]["usd"].as_f64() == Some(0.)
    });
    let gecko_empty = doc["data"].as_array()?.iter().all(|p| {
        p["relationships"]["base_token"]["data"]["id"]
            .as_str()
            .and_then(|s| s.strip_prefix("solana_"))
            == Some(mint)
            && string(&p["attributes"]["reserve_in_usd"])
                .parse::<f64>()
                .ok()
                == Some(0.)
    });
    (dex_empty && gecko_empty).then(|| Coin {
        mint: mint.into(),
        ..Default::default()
    })
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn number(value: &Value) -> f64 {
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

fn valid_mint(mint: &str) -> bool {
    const BASE58: &[u8] = b"123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
    (32..=44).contains(&mint.len()) && mint.bytes().all(|b| BASE58.contains(&b))
}

fn dex_coin(pair: &Value) -> Option<Coin> {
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

fn upsert(coins: &mut Vec<Coin>, coin: Coin) {
    if let Some(existing) = coins.iter_mut().find(|existing| existing.mint == coin.mint) {
        if coin.liquidity > existing.liquidity {
            *existing = coin;
        }
    } else {
        coins.push(coin);
    }
}

fn decode_icon(encoded: &[u8]) -> Option<Vec<u8>> {
    if encoded.len() > ICON_LIMIT {
        return None;
    }
    let format = image::guess_format(encoded).ok()?;
    if !matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP
    ) {
        return None;
    }
    let mut reader = ImageReader::with_format(Cursor::new(encoded), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(ICON_MAX_DIMENSION);
    limits.max_image_height = Some(ICON_MAX_DIMENSION);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let mut image = reader.decode().ok()?.into_rgba8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    for pixel in image.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0;
        let premultiply = |channel: u8| ((u16::from(channel) * u16::from(alpha) + 127) / 255) as u8;
        pixel.0 = [
            premultiply(blue),
            premultiply(green),
            premultiply(red),
            alpha,
        ];
    }

    let longest = width.max(height);
    let target_side = |side: u32| ((side * ICON_SIDE + longest / 2) / longest).max(1);
    let (width, height) = (target_side(width), target_side(height));
    let scaled = imageops::resize(&image, width, height, imageops::FilterType::Triangle);
    let mut canvas = RgbaImage::new(ICON_SIDE, ICON_SIDE);
    imageops::replace(
        &mut canvas,
        &scaled,
        i64::from((ICON_SIDE - width) / 2),
        i64::from((ICON_SIDE - height) / 2),
    );
    Some(canvas.into_raw())
}

#[cfg(test)]
mod tests {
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
}
