use super::*;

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
pub(super) fn crypto_rows(doc: &Value) -> Vec<Coin> {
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
pub(super) fn stocks(doc: &Value) -> Vec<Coin> {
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
    pub(super) async fn crypto(&self, pairs: &str) -> Vec<Coin> {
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
