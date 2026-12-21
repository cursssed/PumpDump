use crate::Coin;
use image::{imageops, ImageFormat, ImageReader, Limits, RgbaImage};
use reqwest::{header, redirect, Client, StatusCode};
use serde_json::Value;
use std::io::Cursor;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

const JSON_LIMIT: usize = 2 * 1024 * 1024;
const ICON_LIMIT: usize = 256 * 1024;
const ICON_SIDE: u32 = 48;
const ICON_MAX_DIMENSION: u32 = 2048;
const CDN: &str = "https://cdn.dexscreener.com";

struct Provider {
    origin: &'static str,
    retry_at: Mutex<Instant>,
}

impl Provider {
    fn new(origin: &'static str) -> Self {
        Self {
            origin,
            retry_at: Mutex::new(Instant::now()),
        }
    }

    fn ready(&self) -> bool {
        Instant::now() >= *self.retry_at.lock().unwrap()
    }

    fn throttle(&self, retry_after: Option<&header::HeaderValue>) {
        let delay = retry_after
            .and_then(|value| value.to_str().ok())
            .and_then(|value| {
                value.parse::<u64>().ok().or_else(|| {
                    let delay = httpdate::parse_http_date(value)
                        .ok()?
                        .duration_since(SystemTime::now())
                        .ok()?;
                    Some(delay.as_secs() + u64::from(delay.subsec_nanos() != 0))
                })
            })
            .unwrap_or(60);
        let until = Instant::now() + Duration::from_secs(delay.clamp(1, 3600));
        let mut retry_at = self.retry_at.lock().unwrap();
        *retry_at = (*retry_at).max(until);
    }
}

#[cfg(any(test, feature = "dev"))]
struct HttpTrace<'a> {
    origin: &'a str,
    #[cfg(test)]
    path: &'a str,
    started: Instant,
    status: u16,
    complete: bool,
    bytes: usize,
}

#[cfg(any(test, feature = "dev"))]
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
    dex: Provider,
    gecko: Provider,
    coinbase: Provider,
    kraken: Provider,
    coingecko: Provider,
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
            dex: Provider::new("https://api.dexscreener.com"),
            gecko: Provider::new("https://api.geckoterminal.com"),
            coinbase: Provider::new("https://api.coinbase.com"),
            kraken: Provider::new("https://api.kraken.com"),
            coingecko: Provider::new("https://api.coingecko.com"),
            cdn: Provider::new(CDN),
        }
    }

    async fn download(
        &self,
        provider: &Provider,
        path: &str,
        accept: &str,
        limit: usize,
    ) -> Option<Download> {
        let client = self.client.as_ref()?;
        if !provider.ready() {
            return None;
        }
        #[cfg(any(test, feature = "dev"))]
        let mut trace = HttpTrace {
            origin: provider.origin,
            #[cfg(test)]
            path,
            started: Instant::now(),
            status: 0,
            complete: false,
            bytes: 0,
        };
        let mut response = client
            .get(format!("{}{path}", provider.origin))
            .header(header::ACCEPT, accept)
            .send()
            .await
            .ok()?;
        let status = response.status();
        #[cfg(any(test, feature = "dev"))]
        {
            trace.status = status.as_u16();
        }
        if status == StatusCode::TOO_MANY_REQUESTS {
            provider.throttle(response.headers().get(header::RETRY_AFTER));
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
        #[cfg(any(test, feature = "dev"))]
        {
            trace.complete = true;
            trace.bytes = body.len();
        }
        Some(Download::Body(body))
    }

    async fn get(&self, provider: &Provider, path: &str) -> Value {
        if let Some(Download::Body(body)) = self
            .download(provider, path, "application/json", JSON_LIMIT)
            .await
        {
            serde_json::from_slice(&body).unwrap_or_default()
        } else {
            Value::Null
        }
    }

    async fn dex_list(&self, exchange: &str) -> Vec<Coin> {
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
        const DEX_PATH: &str = "/api/v2/networks/solana/dexes";
        let mut coins = self.dex_list("pumpfun").await;
        let mut migrated = self.dex_list("pumpswap").await;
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
        coins.sort_by(|a, b| b.cap.partial_cmp(&a.cap).unwrap());
        coins
    }

    pub async fn quote(&self, mint: &str) -> Option<Coin> {
        if !valid_mint(mint) {
            return None;
        }
        let pairs = self
            .get(&self.dex, &format!("/tokens/v1/solana/{mint}"))
            .await;
        let mut best: Option<(bool, Coin)> = None;
        for pair in array(&pairs) {
            let Some(coin) = dex_coin(pair).filter(|coin| coin.mint == mint) else {
                continue;
            };
            let is_pump = matches!(string(&pair["dexId"]), "pumpfun" | "pumpswap");
            if best.as_ref().is_none_or(|(best_is_pump, best)| {
                (is_pump, coin.liquidity) > (*best_is_pump, best.liquidity)
            }) {
                best = Some((is_pump, coin));
            }
        }
        let best = best.map(|(_, coin)| coin);
        if best.as_ref().is_some_and(|coin| coin.liquidity > 0.0) {
            return best;
        }

        self.gecko_pools(
            &format!("/api/v2/networks/solana/tokens/{mint}/pools"),
            Some(mint),
        )
        .await
        .into_iter()
        .next()
        .or(best)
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
        let path = format!("/tokens/solana/{mint}.png?format=png");
        let downloaded = self.download(&self.cdn, &path, ACCEPT, ICON_LIMIT).await;
        let downloaded = match downloaded {
            Some(Download::Redirect(location)) => {
                let allowed =
                    b"/?-_=&0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
                let path = location.strip_prefix(CDN).filter(|path| {
                    path.starts_with("/cms/images/") && path.bytes().all(|b| allowed.contains(&b))
                });
                match path {
                    Some(path) => self.download(&self.cdn, path, ACCEPT, ICON_LIMIT).await,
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
    use super::*;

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
