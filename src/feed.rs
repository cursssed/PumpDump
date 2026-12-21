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
    pub lists: [Listing; 3],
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
    pub rates: VecDeque<f64>,
    pub rate_at: u64,
    pub order: Option<Order>,
    pub result: Option<(Order, Coin)>,
    pub wanted: BTreeSet<String>,
    pub icons: BTreeMap<String, Vec<u8>>,
}
impl Feed {
    pub fn listing(&self) -> &Listing {
        &self.lists[self.section]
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
            self.rate = 0.;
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
    pub fn record(&mut self, c: Coin, t: u64) {
        if c.mint.is_empty() || !c.price.is_finite() || c.price <= 0. {
            return;
        }
        self.stamps.insert(c.mint.clone(), t);
        let hist = self.history.entry(c.mint.clone()).or_default();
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
    loop {
        sleep(Duration::from_millis(90)).await;
        let t = now();
        let (section, fill, fx, detail, id) = {
            let mut a = app.lock().unwrap();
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
            let detail = fill || (!fx && !f.focus.is_empty() && t >= focus_at);
            if !detail && !fx && (t < f.listing().retry_at || !f.focus.is_empty()) {
                continue;
            }
            (
                f.section,
                fill,
                fx,
                detail,
                f.order
                    .as_ref()
                    .map(|o| o.mint.clone())
                    .unwrap_or_else(|| f.focus.clone()),
            )
        };
        let mut data = vec![];
        let mut rate = 0.;
        let mut coin = None;
        if detail {
            coin = m.quote(&id).await
        } else if fx {
            rate = m.sol_usd().await
        } else {
            data = m.section(section).await
        }
        {
            let mut a = app.lock().unwrap();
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
                if f.focus == id {
                    f.quote_failed = coin.is_none();
                    focus_at = end + if f.quote_failed { 10000 } else { 3000 };
                }
                if let Some(c) = &coin {
                    f.record(c.clone(), end)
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
                    f.rates.push_back(rate);
                    if f.rates.len() > 60 {
                        f.rates.pop_front();
                    }
                    f.rate_at = end;
                }
                fx_at = end + if f.rate_failed { 15000 } else { 60000 };
            } else {
                f.lists[section].list_failed = data.is_empty();
                f.lists[section].retry_at = end + if data.is_empty() { 15000 } else { 45000 };
                if !data.is_empty() {
                    f.lists[section].rows.clear();
                    for item in &data {
                        f.record(item.clone(), end);
                    }
                    f.lists[section].rows = data;
                    f.lists[section].list_at = end;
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
                            f.stamps.remove(&id);
                            f.latest.remove(&id);
                        }
                    }
                }
            }
        }
        sleep(Duration::from_millis(310)).await;
    }
}
