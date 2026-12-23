mod ledger;
#[cfg(test)]
pub(crate) use ledger::Trade;
pub(crate) use ledger::{can_credit, positive, Ledger};
#[derive(Clone, Debug, Default)]
pub struct Coin {
    pub mint: String,
    pub name: String,
    pub symbol: String,
    pub price: f64,
    pub cap: f64,
    pub liquidity: f64,
    pub change: f64,
}
#[derive(Clone, Debug, Default)]
pub struct Order {
    pub mint: String,
    pub symbol: String,
    pub buy: bool,
    pub fraction: f64,
    pub target_sol: Option<f64>,
    pub reference: f64,
    pub time: u64,
}
