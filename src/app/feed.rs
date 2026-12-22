use crate::{Coin, Order};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Default)]
pub struct Listing {
    pub rows: Vec<Coin>,
    pub list_failed: bool,
    pub list_at: u64,
    pub retry_at: u64,
}
#[derive(Default)]
pub struct Feed {
    pub section: usize,
    pub sort: usize,
    pub lists: [Listing; 6],
    pub holders: BTreeMap<String, u64>,
    pub historical: BTreeSet<String>,
    pub dead: BTreeSet<String>,
    pub active: bool,
    pub dirty: bool,
    pub rate_failed: bool,
    pub quote_failed: bool,
    pub session: u64,
    pub focus: String,
    pub latest: BTreeMap<String, Coin>,
    pub history: BTreeMap<String, VecDeque<f64>>,
    pub stamps: BTreeMap<String, u64>,
    pub rate: f64,
    pub rate_history: bool,
    pub rates: VecDeque<f64>,
    pub rate_at: u64,
    pub order: Option<Order>,
    pub result: Option<(Order, Coin)>,
    pub wanted: BTreeSet<String>,
    pub icons: BTreeMap<String, Vec<u8>>,
}
impl Feed {
    pub(crate) fn slot(&self) -> usize {
        if self.section == 0 && self.sort > 0 {
            2 + self.sort.min(3)
        } else {
            self.section
        }
    }
    pub fn listing(&self) -> &Listing {
        &self.lists[self.slot()]
    }
    pub fn visible(&mut self, show: bool) {
        if self.active == show {
            return;
        }
        diag!(
            "phone visible={} cancel_pending={}",
            show as u8,
            (self.order.is_some() || self.result.is_some()) as u8
        );
        self.session += 1;
        self.active = show;
        if !show {
            self.order = None;
            self.result = None;
            self.wanted.clear();
            self.icons.clear();
            self.stamps.clear();
            self.holders.clear();
            self.historical.clear();
            self.history.clear();
            self.rate = 0.;
            self.rate_history = false;
            self.rates.clear();
            self.rate_at = 0;
            self.lists = Default::default();
            self.rate_failed = false;
            self.quote_failed = false;
        }
    }
    pub fn request_icons(&mut self, ids: BTreeSet<String>) {
        if self.active {
            self.icons.retain(|id, _| ids.contains(id));
            self.wanted = ids;
        }
    }
    // Only a direct quote may mark a pool as exhausted or confirm recovery.
    pub(crate) fn apply_quote(&mut self, c: Coin, t: u64) {
        if c.price == 0. && c.liquidity == 0. && !c.mint.is_empty() {
            if self.dead.insert(c.mint.clone()) {
                if let Some(h) = self.history.get_mut(&c.mint) {
                    h.push_back(0.);
                    if h.len() > 100 {
                        h.pop_front();
                    }
                }
            }
            self.stamps.insert(c.mint.clone(), t);
            for list in &mut self.lists {
                list.rows.retain(|row| row.mint != c.mint);
            }
            if let Some(old) = self.latest.get_mut(&c.mint) {
                old.cap = 0.;
                old.change = -100.;
                old.price = 0.;
                old.liquidity = 0.;
            }
            return;
        }
        if c.price > 0. && c.liquidity > 0. {
            self.dead.remove(&c.mint);
        }
        self.record(c, t)
    }

    pub fn record(&mut self, c: Coin, t: u64) {
        if c.mint.is_empty() || !c.price.is_finite() || c.price <= 0. {
            return;
        }
        if self.dead.contains(&c.mint) {
            return;
        }
        self.stamps.insert(c.mint.clone(), t);
        let hist = self.history.entry(c.mint.clone()).or_default();
        if self.historical.contains(&c.mint) {
            hist.pop_back();
        }
        hist.push_back(c.price);
        if hist.len() > 100 {
            hist.pop_front();
        }
        for list in &mut self.lists {
            if let Some(row) = list.rows.iter_mut().find(|r| r.mint == c.mint) {
                *row = c.clone();
            }
        }
        self.latest.insert(c.mint.clone(), c);
    }

    pub(crate) fn update_rate(&mut self, rate: f64, end: u64) {
        self.rate_failed = !(rate.is_finite() && rate > 0.);
        if !self.rate_failed {
            self.rate = rate;
            if self.rate_history {
                self.rates.pop_back();
            }
            self.rates.push_back(rate);
            if self.rates.len() > 60 {
                self.rates.pop_front();
            }
            self.rate_at = end;
        }
    }
    pub(crate) fn update_listing(
        &mut self,
        slot: usize,
        mut data: Vec<Coin>,
        holders: BTreeMap<String, u64>,
        end: u64,
    ) {
        self.lists[slot].list_failed = data.is_empty();
        self.lists[slot].retry_at = end + if data.is_empty() { 15000 } else { 45000 };
        if !data.is_empty() {
            if slot == 5 {
                self.holders = holders
            }
            data.retain(|row| !self.dead.contains(&row.mint));
            self.lists[slot].list_failed = data.is_empty();
            self.lists[slot].rows.clear();
            for item in &data {
                self.record(item.clone(), end);
            }
            self.lists[slot].rows = data;
            self.lists[slot].list_at = end;
            self.prune(end);
        }
    }
    fn prune(&mut self, end: u64) {
        if self.latest.len() > 512 {
            let remove: Vec<_> = self
                .latest
                .keys()
                .filter(|id| {
                    **id != self.focus
                        && end.saturating_sub(*self.stamps.get(*id).unwrap_or(&0)) > 600000
                })
                .cloned()
                .collect();
            for id in remove {
                self.history.remove(&id);
                self.historical.remove(&id);
                self.dead.remove(&id);
                self.stamps.remove(&id);
                self.latest.remove(&id);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn market_slots_and_exhaustion_recovery() {
        let mut f = Feed::default();
        for sort in 0..4 {
            f.sort = sort;
            let slot = f.slot();
            f.lists[slot].list_at = sort as u64;
        }
        f.section = 1;
        assert_eq!(f.listing().list_at, 0);
        f.section = 0;
        f.sort = 2;
        assert_eq!(f.listing().list_at, 2);
        let mut c = Coin {
            mint: "token".into(),
            price: 1.,
            liquidity: 10.,
            ..Default::default()
        };
        f.record(c.clone(), 1);
        f.apply_quote(
            Coin {
                mint: "token".into(),
                ..Default::default()
            },
            2,
        );
        assert!(f.dead.contains("token"));
        assert_eq!(f.stamps["token"], 2);
        f.record(c.clone(), 3);
        assert_eq!(f.latest["token"].price, 0.);
        f.history
            .insert("token".into(), VecDeque::from([1., 2., 3.]));
        f.historical.insert("token".into());
        c.price = 4.;
        f.apply_quote(c, 3);
        assert!(!f.dead.contains("token"));
        assert_eq!(f.history["token"], vec![1., 2., 4.]);
    }
}
