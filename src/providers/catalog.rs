use super::*;

// Solana xStocks. Verify new mints against the issuer authorities and DEX liquidity.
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
    (
        "XsCPL9dNWBMvFtTmwcCA5v3xWPSMEBCszbQdiLLq6aN",
        "GOOGLx",
        "Alphabet",
        "/655f3efc4be468487052e35a/6ab558966499374b02ce123e_GOOGLx.png",
    ),
    (
        "XsgSaSvNSqLTtFuyWPBhK9196Xb9Bbdyjj4fH3cPJGo",
        "AVGOx",
        "Broadcom",
        "/655f3efc4be468487052e35a/6ab558a661dc537a4028709c_AVGOx.png",
    ),
    (
        "XsXcJ6GZ9kVnjqGsjBnktRcuwMBmvKWh8S93RefZ1rF",
        "AMDx",
        "AMD",
        "/655f3efc4be468487052e35a/6ab5588fb3bf33c485b1c92a_AMDx.png",
    ),
    (
        "XsoBhf2ufR8fTyNSjqfU71DYGaE6Z3SUGAidpzriAA4",
        "PLTRx",
        "Palantir",
        "/655f3efc4be468487052e35a/6ab558d84bd4bff600d8ea92_PLTRx.png",
    ),
    (
        "XsjFwUPiLofddX5cWFHW35GCbXcSu1BCUGfxoQAQjeL",
        "ORCLx",
        "Oracle",
        "/655f3efc4be468487052e35a/6ab558d7cc18aae95568d4d5_ORCLx.png",
    ),
    (
        "XspwhyYPdWVM8XBHZnpS9hgyag9MKjLRyE3tVfmCbSr",
        "IBMx",
        "IBM",
        "/655f3efc4be468487052e35a/6ab558c3d801958e4c7b80aa_IBMx.png",
    ),
    (
        "XsP7xzNPvEHS1m6qfanPUGjNmdnmsLKEoNAnHjdxxyZ",
        "MSTRx",
        "MicroStrategy",
        "/655f3efc4be468487052e35a/6ab558cf24c352a05e78a8eb_MSTRx.png",
    ),
    (
        "XsueG8BtpquVJX9LVLLEGuViXUungE6WmK5YZ3p3bd1",
        "CRCLx",
        "Circle",
        "/655f3efc4be468487052e35a/6ab558aa9c505804887ec2a9_CRCLx.png",
    ),
    (
        "Xsf9mBktVB9BSU5kf4nHxPq5hCBJ2j2ui3ecFGxPRGc",
        "GMEx",
        "GameStop",
        "/655f3efc4be468487052e35a/6ab558b961dc537a4028764f_GMEx.png",
    ),
    (
        "XsaBXg8dU5cPM6ehmVctMkVqoiRG2ZjMo1cyBJ3AykQ",
        "KOx",
        "Coca-Cola",
        "/655f3efc4be468487052e35a/6ab558ac93cedf3d16c0f666_KOx.png",
    ),
    (
        "Xs151QeqTCiuKtinzfRATnUESM2xTU6V9Wy8Vy538ci",
        "WMTx",
        "Walmart",
        "/655f3efc4be468487052e35a/6ab5590a7894199fc789aef8_WMTx.png",
    ),
    (
        "XsMAqkcKsUewDrzVkait4e5u4y8REgtyS7jWgCpLV2C",
        "JPMx",
        "JPMorgan Chase",
        "/655f3efc4be468487052e35a/6ab558c41abfe5f1248fc849_JPMx.png",
    ),
    (
        "XsqgsbXwWogGJsNcVZ3TyVouy2MbTkfCFhCGGGcQZ2p",
        "Vx",
        "Visa",
        "/655f3efc4be468487052e35a/6ab55908bcc2bbda222307c6_Vx.png",
    ),
    (
        "Xsnuv4omNoHozR6EEW5mXkw8Nrny5rB3jVfLqi6gKMH",
        "LLYx",
        "Eli Lilly",
        "/655f3efc4be468487052e35a/6ab558b5b4fd3906838e4fd0_LLYx.png",
    ),
    (
        "XsaHND8sHyfMfsWPj6kSdd5VwvCayZvjYgKmmcNL5qh",
        "XOMx",
        "Exxon Mobil",
        "/655f3efc4be468487052e35a/6ab558b796baf06091e2aec8_XOMx.png",
    ),
];
pub const CRYPTO: &[(&str, &str, &str, &str)] = &[
    ("XBTUSD", "XXBTZUSD", "BTC", "Bitcoin"),
    ("ETHUSD", "XETHZUSD", "ETH", "Ethereum"),
    ("XRPUSD", "XXRPZUSD", "XRP", "XRP"),
    ("ADAUSD", "ADAUSD", "ADA", "Cardano"),
    ("AVAXUSD", "AVAXUSD", "AVAX", "Avalanche"),
    ("LINKUSD", "LINKUSD", "LINK", "Chainlink"),
    ("DOTUSD", "DOTUSD", "DOT", "Polkadot"),
    ("LTCUSD", "XLTCZUSD", "LTC", "Litecoin"),
];
// Wallet history and positions opened before 0.7.1 still need SOL quotes.
pub(super) fn spot_pairs(
) -> impl Iterator<Item = (&'static str, &'static str, &'static str, &'static str)> {
    CRYPTO
        .iter()
        .copied()
        .chain([("SOLUSD", "SOLUSD", "SOL", "Solana")])
}

pub fn stock(id: &str) -> bool {
    STOCKS.iter().any(|a| a.0 == id)
}
pub fn spot(id: &str) -> bool {
    id.starts_with("kraken:")
}
pub(super) fn crypto_rows(doc: &Value) -> Vec<Coin> {
    spot_pairs()
        .filter_map(|(pair, key, symbol, name)| {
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
                let mut rows = self
                    .crypto(&CRYPTO.iter().map(|a| a.0).collect::<Vec<_>>().join(","))
                    .await;
                rows.retain(|c| c.mint != "kraken:SOLUSD");
                rows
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
