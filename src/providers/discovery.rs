use super::*;
impl Market {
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

    pub(super) async fn gecko_pools(&self, path: &str, mint: Option<&str>) -> Vec<Coin> {
        let document = self
            .get(&self.gecko, &format!("{path}?include=base_token"))
            .await;
        self.gecko_rows(&document, mint)
    }

    pub(super) fn gecko_rows(&self, document: &Value, mint: Option<&str>) -> Vec<Coin> {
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
}
