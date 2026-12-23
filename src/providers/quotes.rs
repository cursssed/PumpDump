use super::{catalog::stocks, http::PATIENCE, *};
impl Market {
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
            if !catalog::spot_pairs().any(|a| a.0 == pair) {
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
}

// Why the DEX Screener answer was not enough. Only written to the local log.
pub(super) fn dex_reject(pairs: &Value, mint: &str) -> &'static str {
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
pub(super) fn confirmed_loss(mint: &str, pairs: &Value, doc: &Value) -> Option<Coin> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gecko_cache_is_display_only_and_expires() {
        let mut market = Market::new();
        // Make a network miss deterministic without calling a public provider.
        market.client = None;
        let mint = "fixture";
        let doc = serde_json::json!({"data": ["display-only"]});
        let cache = |at| {
            market
                .gecko_docs
                .lock()
                .unwrap()
                .insert(mint.into(), (at, doc.clone()));
        };
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                cache(Instant::now());
                assert_eq!(market.gecko_doc(mint, false).await, doc);
                assert!(market.gecko_doc(mint, true).await.is_null());
                assert!(market.gecko_doc("unrelated", false).await.is_null());
                cache(Instant::now() - Duration::from_secs(9));
                assert!(market.gecko_doc(mint, false).await.is_null());
            });
    }
}
