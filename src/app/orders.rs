use super::App;
use crate::{now, Order};
impl App {
    pub fn finish(&mut self) {
        let Some((order, coin)) = self.feed.result.take() else {
            return;
        };
        diag!("order.response age_ms={}", now().wrapping_sub(order.time));
        if self.locked
            || !self.fresh()
            || now().wrapping_sub(order.time) > 15_000
            || coin.mint != order.mint
            || !(coin.price > 0.0)
        {
            self.say("Quote expired - cancelled");
            return;
        }

        let mut candidate = self.wallet.clone();
        if !candidate.trade(
            order.buy,
            &order.mint,
            &order.symbol,
            order.fraction,
            coin.price,
            coin.liquidity,
            self.feed.rate,
        ) {
            self.say("No fill - check liquidity");
            return;
        }

        if self.publish(candidate, None) {
            diag!("order.filled age_ms={}", now().wrapping_sub(order.time));
            let delta = coin.price / order.reference - 1.0;
            if delta < -0.15 {
                self.say(if order.buy {
                    "Caught the dump!"
                } else {
                    "Late exit - dumped!"
                });
            } else {
                let action = if order.buy { "Bought" } else { "Sold" };
                self.say(format!("{action} {}", order.symbol));
            }
        }
    }

    pub(super) fn queue_order(&mut self) {
        if self.feed.dead.contains(&self.feed.focus) {
            self.say("No liquidity");
            return;
        }
        if !self.available() {
            return;
        }
        if !self.fresh() {
            self.say("Waiting for SOL/USD");
            return;
        }
        let Some(coin) = self.feed.latest.get(&self.feed.focus) else {
            self.say("Waiting for fresh price");
            return;
        };
        let stamp = *self.feed.stamps.entry(coin.mint.clone()).or_default();
        if self.feed.quote_failed
            || !(coin.price > 0.0)
            || stamp == 0
            || now().wrapping_sub(stamp) > 20_000
        {
            self.say("Waiting for fresh price");
            return;
        }
        let fraction = if self.buy {
            if self.wallet.sol < self.amount() {
                self.say("Get SOL in Wallet");
                return;
            }
            self.amount() / self.wallet.sol
        } else {
            if !self.wallet.positions.contains_key(&coin.mint) {
                self.say("No position");
                return;
            }
            Self::PERCENTS[self.ask] as f64 / 100.0
        };

        diag!(
            "order.queued side={}",
            if self.buy { "buy" } else { "sell" }
        );
        self.feed.order = Some(Order {
            mint: coin.mint.clone(),
            symbol: coin.symbol.clone(),
            buy: self.buy,
            fraction,
            reference: coin.price,
            time: now(),
        });
    }
}
