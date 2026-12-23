mod catalog;
mod charts;
mod discovery;
mod http;
mod icons;
mod parsing;
mod quotes;
#[cfg(test)]
mod tests;
mod throttle;

use crate::Coin;
#[cfg(any(test, feature = "gallery"))]
pub(crate) use catalog::CRYPTO;
pub(crate) use catalog::{spot, stock, STOCKS};
use parsing::*;
use reqwest::{redirect, Client};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use throttle::Provider;
const CDN: &str = "https://cdn.dexscreener.com";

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
}
