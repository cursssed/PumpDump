use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
    pub reference: f64,
    pub time: u64,
}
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
    fn slot(&self) -> usize {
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
}
use crate::{market::Market, model::App, now};
use std::sync::{Arc, Mutex};
use tokio::{
    sync::watch,
    time::{sleep, Duration},
};
pub type Shared = Arc<Mutex<App>>;
pub fn worker(app: Shared, mut visible: watch::Receiver<u64>) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    rt.block_on(async move {
        let mut client = None;
        while visible.changed().await.is_ok() {
            let generation = *visible.borrow_and_update();
            if generation == 0 {
                continue;
            }
            let market = client.get_or_insert_with(Market::new);
            // Dropping the active futures cancels the HTTP bodies and pending retries.
            tokio::select! {biased;
            change=visible.changed()=>{if change.is_err(){break}visible.mark_changed();},
            _=quotes(&app,market,generation)=>{},
            _=images(&app,market,generation)=>{},
            _=charts(&app,market,generation)=>{},
            }
        }
    });
}
async fn images(app: &Shared, m: &Market, generation: u64) {
    loop {
        sleep(Duration::from_millis(230)).await;
        let id = {
            let a = app.lock().unwrap();
            let f = &a.feed;
            if f.session != generation || !f.active {
                return;
            }
            f.wanted
                .iter()
                .find(|id| !f.icons.contains_key(*id))
                .cloned()
        };
        let Some(id) = id else { continue };
        let t = now();
        let pixels = m.icon(&id).await;
        let mut a = app.lock().unwrap();
        let f = &mut a.feed;
        if f.session != generation || !f.active {
            return;
        }
        diag!(
            "icon ok={} ms={} cached={} wanted={}",
            (!pixels.is_empty()) as u8,
            now() - t,
            f.icons.len(),
            f.wanted.len()
        );
        if f.wanted.contains(&id) {
            f.icons.insert(id, pixels);
            f.dirty = true;
        }
    }
}
async fn quotes(app: &Shared, m: &Market, generation: u64) {
    let (mut fx_at, mut focus_at) = (0, 0);
    let mut last = String::new();
    let mut watch_at = BTreeMap::<String, u64>::new();
    let mut next_watch = 0;
    loop {
        sleep(Duration::from_millis(90)).await;
        let t = now();
        let (section, slot, sort, fill, fx, detail, watching, id) = {
            let mut a = app.lock().unwrap();
            let browsing = a.tab == 0;
            let watch_id = if a.tab == 1 && t >= next_watch && a.feed.focus.is_empty() {
                a.wallet
                    .positions
                    .keys()
                    .filter(|id| t >= watch_at.get(*id).copied().unwrap_or_default())
                    .min_by_key(|id| watch_at.get(*id).copied().unwrap_or_default())
                    .cloned()
            } else {
                None
            };
            let f = &mut a.feed;
            if f.session != generation || !f.active {
                return;
            }
            if last != f.focus {
                last.clone_from(&f.focus);
                focus_at = 0;
                f.quote_failed = false
            }
            let fill = f.order.is_some();
            if f.order.as_ref().is_some_and(|o| t < o.time + 1500) {
                continue;
            }
            let fx = !fill && t >= fx_at;
            let watching = !fill && !fx && watch_id.is_some();
            let detail = watching || fill || (!fx && !f.focus.is_empty() && t >= focus_at);
            if !detail && !fx && (!browsing || t < f.listing().retry_at || !f.focus.is_empty()) {
                continue;
            }
            (
                f.section,
                f.slot(),
                f.sort,
                fill,
                fx,
                detail,
                watching,
                f.order
                    .as_ref()
                    .map(|o| o.mint.clone())
                    .or(watch_id)
                    .unwrap_or_else(|| f.focus.clone()),
            )
        };
        let mut data = vec![];
        let mut holders = BTreeMap::new();
        let mut rate = 0.;
        let mut coin = None;
        if detail {
            coin = if fill {
                m.quote_fresh(&id).await
            } else {
                m.quote(&id).await
            }
        } else if fx {
            rate = m.sol_usd().await
        } else {
            data = if section != 0 {
                m.section(section).await
            } else if sort == 3 {
                let (rows, counts) = m.holder_rows().await;
                holders = counts;
                rows
            } else {
                m.memes(sort).await
            }
        }
        {
            let mut a = app.lock().unwrap();
            let selecting = !detail && !fx && a.tab == 0 && !a.detail && a.feed.slot() == slot;
            let selected = selecting
                .then(|| {
                    a.feed
                        .listing()
                        .rows
                        .get(a.index)
                        .map(|row| row.mint.clone())
                })
                .flatten();
            let f = &mut a.feed;
            if f.session != generation || !f.active {
                return;
            }
            let end = now();
            f.dirty = true;
            diag!(
                "feed section={section} kind={} ms={} ok={} rows={} tracked={}",
                if fill {
                    "fill"
                } else if fx {
                    "rate"
                } else if watching {
                    "watch"
                } else if detail {
                    "quote"
                } else {
                    "list"
                },
                end - t,
                (if detail {
                    coin.is_some()
                } else if fx {
                    rate > 0.
                } else {
                    !data.is_empty()
                }) as u8,
                data.len(),
                f.latest.len()
            );
            if detail {
                if watching {
                    watch_at.insert(id.clone(), end + if coin.is_none() { 30000 } else { 12000 });
                    next_watch = end + 1400;
                } else if !fill && f.focus != id {
                    continue;
                }
                if f.focus == id {
                    f.quote_failed = coin.is_none();
                    focus_at = end + if f.quote_failed { 10000 } else { 3000 };
                }
                if let Some(c) = &coin {
                    f.apply_quote(c.clone(), end)
                }
                if fill {
                    if let Some(o) = f.order.take() {
                        f.result = Some((o, coin.unwrap_or_default()));
                    }
                }
            } else if fx {
                f.rate_failed = !(rate.is_finite() && rate > 0.);
                if !f.rate_failed {
                    f.rate = rate;
                    if f.rate_history {
                        f.rates.pop_back();
                    }
                    f.rates.push_back(rate);
                    if f.rates.len() > 60 {
                        f.rates.pop_front();
                    }
                    f.rate_at = end;
                }
                fx_at = end + if f.rate_failed { 15000 } else { 60000 };
            } else {
                f.lists[slot].list_failed = data.is_empty();
                f.lists[slot].retry_at = end + if data.is_empty() { 15000 } else { 45000 };
                if !data.is_empty() {
                    if slot == 5 {
                        f.holders = holders
                    }
                    data.retain(|row| !f.dead.contains(&row.mint));
                    f.lists[slot].list_failed = data.is_empty();
                    f.lists[slot].rows.clear();
                    for item in &data {
                        f.record(item.clone(), end);
                    }
                    f.lists[slot].rows = data;
                    f.lists[slot].list_at = end;
                    if f.latest.len() > 512 {
                        let remove: Vec<_> = f
                            .latest
                            .keys()
                            .filter(|id| {
                                **id != f.focus
                                    && end.saturating_sub(*f.stamps.get(*id).unwrap_or(&0)) > 600000
                            })
                            .cloned()
                            .collect();
                        for id in remove {
                            f.history.remove(&id);
                            f.historical.remove(&id);
                            f.dead.remove(&id);
                            f.stamps.remove(&id);
                            f.latest.remove(&id);
                        }
                    }
                }
                if let Some(index) = selected
                    .and_then(|mint| f.listing().rows.iter().position(|row| row.mint == mint))
                {
                    a.index = index
                }
            }
        }
        sleep(Duration::from_millis(310)).await;
    }
}

// History is never executable. Keep one live point after the provider's 5m closes.
async fn charts(app: &Shared, m: &Market, generation: u64) {
    let mut retries = BTreeMap::<String, u64>::new();
    let mut next = [0; 2];
    loop {
        sleep(Duration::from_millis(210)).await;
        let t = now();
        let id = {
            let a = app.lock().unwrap();
            let f = &a.feed;
            if f.session != generation || !f.active {
                return;
            }
            if f.order.is_some() || f.result.is_some() {
                continue;
            }
            let due = |id: &str| {
                t >= retries.get(id).copied().unwrap_or_default()
                    && t >= next[crate::market::spot(id) as usize]
                    && !f.dead.contains(id)
            };
            if !f.focus.is_empty() {
                due(&f.focus).then(|| f.focus.clone())
            } else if a.tab == 3 && due("kraken:SOLUSD") {
                Some("kraken:SOLUSD".to_owned())
            } else if a.tab == 0 && f.section != 0 {
                f.listing()
                    .rows
                    .iter()
                    .skip(a.index.saturating_sub(4))
                    .take(5)
                    .find(|c| due(&c.mint))
                    .map(|c| c.mint.clone())
            } else {
                None
            }
        };
        let Some(id) = id else { continue };
        let prices = m.history(&id, 5).await;
        let end = now();
        let spot = crate::market::spot(&id);
        next[spot as usize] = end + if spot { 1600 } else { 6000 };
        retries.insert(
            id.clone(),
            end + if prices.len() < 2 { 45000 } else { 300000 },
        );
        retries.retain(|_, until| *until > end);
        let mut a = app.lock().unwrap();
        let f = &mut a.feed;
        if f.session != generation || !f.active {
            return;
        }
        diag!("feed kind=history bars={} ms={}", prices.len(), end - t);
        if prices.len() < 2 || f.dead.contains(&id) {
            continue;
        }
        if id == "kraken:SOLUSD" && f.rate > 0. {
            f.rates = prices.iter().copied().collect();
            f.rates.push_back(f.rate);
            f.rate_history = true;
            f.dirty = true;
        }
        let Some(last) = f
            .latest
            .get(&id)
            .map(|coin| coin.price)
            .or_else(|| (id == "kraken:SOLUSD").then_some(f.rate))
            .filter(|price| *price > 0.)
        else {
            continue;
        };
        let mut points = VecDeque::from(prices);
        if points.len() >= 100 {
            points.pop_front();
        }
        points.push_back(last);
        f.historical.insert(id.clone());
        f.history.insert(id, points);
        f.dirty = true;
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
