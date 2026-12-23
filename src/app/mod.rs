mod amount;
pub(crate) mod feed;
mod navigation;
mod orders;
pub(crate) mod runtime;
mod saves;
#[cfg(test)]
mod tests;

use crate::{
    domain::{positive, Ledger},
    now, Coin, Feed,
};
use std::path::PathBuf;
pub struct AmountEdit {
    pub value: i64,
    pub place: usize,
    typing: bool,
}
pub struct App {
    pub feed: Feed,
    pub wallet: Ledger,
    pub file: PathBuf,
    bridge: Option<crate::platform::vise::story::Bridge>,
    generation: u64,
    pub bank: Option<i64>,
    pub receipt: Option<(i64, u64)>,
    pub locked: bool,
    pub detail: bool,
    pub buy: bool,
    pub tab: usize,
    pub index: usize,
    pub size: usize,
    pub exact: Option<i64>,
    pub editor: Option<AmountEdit>,
    pub profile_row: usize,
    pub presets: bool,
    pub deposit: bool,
    pub unsaved: bool,
    pub bid: usize,
    pub ask: usize,
    pub sell_sol: usize,
    pub buy_percent: usize,
    pub percent_mode: Option<bool>,
    pub mode_focus: bool,
    pub notice: String,
    pub until: u64,
}

impl Default for App {
    fn default() -> Self {
        Self {
            feed: Feed::default(),
            wallet: Ledger::default(),
            file: PathBuf::new(),
            locked: false,
            bridge: None,
            generation: 0,
            bank: None,
            receipt: None,
            detail: false,
            buy: true,
            tab: 0,
            index: 0,
            size: 1,
            exact: None,
            editor: None,
            profile_row: 0,
            presets: false,
            deposit: true,
            unsaved: false,
            bid: 2,
            ask: 3,
            sell_sol: 2,
            buy_percent: 1,
            percent_mode: None,
            mode_focus: false,
            notice: String::new(),
            until: 0,
        }
    }
}

impl App {
    pub const SIZES: &'static [f64] = &[
        0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 25., 50., 100., 250., 500., 1000., 2500.,
        5000., 10000., 25000., 50000., 100000., 250000., 500000., 1000000.,
    ];
    pub const PERCENTS: [i32; 4] = [10, 25, 50, 100];

    pub fn amount(&self) -> f64 {
        Self::SIZES[self.bid]
    }

    pub fn percent(&self) -> bool {
        self.percent_mode.unwrap_or(self.tab == 1)
    }

    pub fn size_label(&self, buy: bool) -> String {
        if self.percent() {
            format!(
                "{}%",
                Self::PERCENTS[if buy { self.buy_percent } else { self.ask }]
            )
        } else {
            let sol = if buy {
                self.amount()
            } else {
                Self::SIZES[self.sell_sol]
            };
            format!("{sol} SOL")
        }
    }

    pub fn fraction(&self) -> f64 {
        Self::PERCENTS[self.size] as f64 / 100.0
    }

    pub fn fresh(&self) -> bool {
        self.feed.active
            && !self.feed.rate_failed
            && positive(self.feed.rate)
            && now().wrapping_sub(self.feed.rate_at) < 150_000
    }

    pub fn say(&mut self, message: impl Into<String>) {
        self.notice = message.into();
        self.until = now() + 5500;
    }

    pub fn items(&self) -> Vec<Coin> {
        if self.tab == 0 {
            return self.feed.listing().rows.clone();
        }
        self.wallet
            .positions
            .iter()
            .map(|(mint, position)| {
                self.feed.latest.get(mint).cloned().unwrap_or_else(|| Coin {
                    mint: mint.clone(),
                    symbol: position.symbol.clone(),
                    name: position.symbol.clone(),
                    price: 0.0,
                    cap: 0.0,
                    change: 0.0,
                    liquidity: 0.0,
                })
            })
            .collect()
    }

    pub fn visible(&mut self, show: bool) {
        if !show {
            self.editor = None;
        }
        if show && !self.feed.active {
            self.profile_row = 0;
        }
        if !show && (self.feed.order.is_some() || self.feed.result.is_some()) {
            self.say("Hidden · order cancelled");
        }
        self.feed.visible(show);
    }

    fn available(&self) -> bool {
        !self.locked && self.feed.order.is_none() && self.feed.result.is_none()
    }
}

fn cycle(index: usize, delta: isize, count: usize) -> usize {
    (index as isize + delta).rem_euclid(count as isize) as usize
}
