use super::*;
use std::time::SystemTime;

fn closes(rows: &Value) -> Vec<f64> {
    let mut ticks = std::collections::BTreeMap::new();
    for row in array(rows) {
        let t = row[0].as_u64().unwrap_or_default();
        let price = number(&row[4]);
        if t != 0 && price > 0. {
            ticks.insert(t, price);
        }
    }
    ticks
        .into_values()
        .rev()
        .take(100)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

impl Market {
    pub async fn history(&self, mint: &str, interval: usize) -> Vec<f64> {
        if !matches!(interval, 1 | 5 | 15 | 60 | 240 | 1440) {
            return vec![];
        }
        if let Some(pair) = mint.strip_prefix("kraken:") {
            let Some((_, key, _, _)) = catalog::spot_pairs().find(|row| row.0 == pair) else {
                return vec![];
            };
            let now = SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let since = now.saturating_sub(interval as u64 * 60 * 32);
            let doc = self
                .get(
                    &self.kraken,
                    &format!("/0/public/OHLC?pair={pair}&interval={interval}&since={since}"),
                )
                .await;
            return closes(&doc["result"][key]);
        }
        if !valid_mint(mint) || !self.gecko.ready() {
            return vec![];
        }
        let cached = self.pools.lock().unwrap().get(mint).cloned();
        let pool = match cached {
            Some(pool) => pool,
            None => {
                let pairs = self
                    .get(&self.dex, &format!("/tokens/v1/solana/{mint}"))
                    .await;
                let Some(pool) = best_pair(&pairs, mint)
                    .map(|p| string(&p["pairAddress"]))
                    .filter(|id| valid_mint(id))
                else {
                    return vec![];
                };
                pool.to_string()
            }
        };
        let (period, agg) = match interval {
            1440 => ("day", 1),
            60 | 240 => ("hour", interval / 60),
            _ => ("minute", interval),
        };
        // History queues behind quotes and gives up quickly instead of competing with them.
        let doc=self.get_within(&self.gecko,&format!("/api/v2/networks/solana/pools/{pool}/ohlcv/{period}?aggregate={agg}&limit=100&currency=usd&token=base"),Duration::from_secs(2)).await;
        if doc["meta"]["base"]["address"]
            .as_str()
            .is_some_and(|id| id != mint)
        {
            return vec![];
        }
        closes(&doc["data"]["attributes"]["ohlcv_list"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn history_validates_and_orders_by_time() {
        let rows = serde_json::json!([
            [3, 1, 1, 1, "10.5"],
            [2, 1, 1, 1, 5],
            [1, 1, 1, 1, "NaN"],
            [3, 1, 1, 1, 11],
            []
        ]);
        assert_eq!(closes(&rows), vec![5., 11.]);
    }

    #[test]
    #[ignore = "public market history"]
    fn live_history() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let market = Market::new();
                for id in [
                    "kraken:XBTUSD",
                    "9pxxZhzPLxn8ANm5oYd5zeMMBnW6K6uLWqHTTwGCpump",
                ] {
                    let prices = market.history(id, 5).await;
                    println!("{id}: {} closes", prices.len());
                    assert!(prices.len() > 1 && prices.len() <= 100)
                }
            });
    }
}
