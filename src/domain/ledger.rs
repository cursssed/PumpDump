use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize)]
pub struct Position {
    #[serde(rename = "costSol")]
    pub cost_sol: f64,
    pub symbol: String,
    pub units: f64,
}

const HISTORY_LIMIT: usize = 500;

#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub symbol: String,
    pub mint: String,
    pub buy: bool,
    pub units: f64,
    pub sol: f64,
    pub pnl_sol: f64,
    pub time: u64,
}

impl Trade {
    fn valid(&self) -> bool {
        !self.symbol.is_empty()
            && !self.mint.is_empty()
            && positive(self.units)
            && positive(self.sol)
            && self.pnl_sol.is_finite()
            && self.pnl_sol <= self.sol
            && (!self.buy || self.pnl_sol == 0.0)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Ledger {
    pub history: Vec<Trade>,
    #[serde(rename = "realizedSol")]
    pub realized_sol: f64,
    pub positions: BTreeMap<String, Position>,
    pub sol: f64,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            positions: BTreeMap::new(),
            history: Vec::new(),
            realized_sol: 0.0,
            sol: 0.0,
        }
    }
}

pub(crate) fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn valid_fraction(fraction: f64) -> bool {
    positive(fraction) && fraction <= 1.0
}

pub(crate) fn can_credit(balance: f64, amount: f64) -> bool {
    let total = balance + amount;
    positive(amount) && total.is_finite() && total > balance
}

fn read_number(value: &Value) -> Option<f64> {
    let number = value.as_f64()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

const NET_INPUT: f64 = 0.997;

fn pool_output_usd(input_usd: f64, reserve_usd: f64) -> f64 {
    if !positive(input_usd) || !positive(reserve_usd) {
        return 0.0;
    }

    let net_input = input_usd * NET_INPUT;
    // Use the smaller value as the numerator to avoid overflow in the ratio.
    if net_input <= reserve_usd {
        net_input / (1.0 + net_input / reserve_usd)
    } else {
        reserve_usd / (1.0 + reserve_usd / net_input)
    }
}

impl Ledger {
    // Invert pool_output_usd for an exact net payout. Never silently sell
    // the whole position if a price drop puts the target out of reach.
    pub fn sell_fraction(&self, coin: &super::Coin, rate: f64, target: f64) -> Option<f64> {
        let value = self.positions.get(&coin.mint)?.units * coin.price;
        let reserve = coin.liquidity / 2.;
        let output = rate * target;
        if !positive(value) || !positive(reserve) || !positive(output) || output >= reserve {
            return None;
        }
        let fraction = (output / value) / (NET_INPUT * (1. - output / reserve));
        valid_fraction(fraction).then_some(fraction)
    }

    // Recorded on the candidate ledger, so a failed save discards the fill too.
    fn record_fill(&mut self, trade: Trade) {
        if self.history.len() == HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.realized_sol += trade.pnl_sol;
        self.history.push(trade);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trade(
        &mut self,
        buy: bool,
        mint: &str,
        symbol: &str,
        fraction: f64,
        price_usd: f64,
        liquidity_usd: f64,
        sol_usd: f64,
    ) -> bool {
        if mint.is_empty()
            || !valid_fraction(fraction)
            || !positive(price_usd)
            || !positive(liquidity_usd)
            || !positive(sol_usd)
        {
            return false;
        }

        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        // Quoted liquidity is the combined value of both sides of the pool.
        let reserve_usd = liquidity_usd / 2.0;
        if buy {
            let spent = self.sol * fraction;
            let received = pool_output_usd(spent * sol_usd, reserve_usd) / price_usd;
            if symbol.is_empty()
                || !positive(spent)
                || !positive(received)
                || self.sol - spent >= self.sol
            {
                return false;
            }

            if let Some(position) = self.positions.get_mut(mint) {
                if !can_credit(position.units, received) || !can_credit(position.cost_sol, spent) {
                    return false;
                }

                position.units += received;
                position.cost_sol += spent;
            } else {
                self.positions.insert(
                    mint.to_owned(),
                    Position {
                        symbol: symbol.to_owned(),
                        units: received,
                        cost_sol: spent,
                    },
                );
            }

            self.sol -= spent;
            self.record_fill(Trade {
                symbol: symbol.to_owned(),
                mint: mint.to_owned(),
                buy,
                units: received,
                sol: spent,
                pnl_sol: 0.0,
                time,
            });
            return true;
        }

        let Some(position) = self.positions.get_mut(mint) else {
            return false;
        };
        let units = position.units * fraction;
        let remaining = position.units - units;
        let received = pool_output_usd(units * price_usd, reserve_usd) / sol_usd;
        if !positive(units) || remaining >= position.units || !can_credit(self.sol, received) {
            return false;
        }

        // Allocate the weighted average entry cost in proportion to units sold.
        let remaining_cost = position.cost_sol * (remaining / position.units);
        let pnl_sol = received - (position.cost_sol - remaining_cost);
        if !(self.realized_sol + pnl_sol).is_finite() {
            return false;
        }
        let symbol = position.symbol.clone();
        if remaining == 0.0 {
            self.positions.remove(mint);
        } else {
            position.cost_sol = remaining_cost;
            position.units = remaining;
        }

        self.sol += received;
        self.record_fill(Trade {
            symbol,
            mint: mint.to_owned(),
            buy,
            units,
            sol: received,
            pnl_sol,
            time,
        });
        true
    }

    pub(crate) fn from_json(data: &Value) -> Option<Self> {
        let sol = read_number(data.get("sol")?)?;
        let holdings = data.get("positions")?.as_object()?;
        let mut positions = BTreeMap::new();
        for (mint, value) in holdings {
            let symbol = value.get("symbol")?.as_str()?;
            let units = read_number(value.get("units")?)?;
            let cost_sol = read_number(value.get("costSol")?)?;
            if mint.is_empty() || symbol.is_empty() || units == 0.0 {
                return None;
            }

            positions.insert(
                mint.clone(),
                Position {
                    symbol: symbol.to_owned(),
                    units,
                    cost_sol,
                },
            );
        }

        let (history, realized_sol) = match (data.get("history"), data.get("realizedSol")) {
            (None, None) => (Vec::new(), 0.0),
            (Some(rows), Some(total)) => {
                let total = total.as_f64()?;
                if !total.is_finite() || rows.as_array()?.len() > HISTORY_LIMIT {
                    return None;
                }
                let trades: Vec<Trade> = serde::Deserialize::deserialize(rows).ok()?;
                if !trades.iter().all(Trade::valid) {
                    return None;
                }
                (trades, total)
            }
            _ => return None,
        };
        Some(Self {
            history,
            realized_sol,

            sol,
            positions,
        })
    }
}

#[cfg(test)]
mod tests;
