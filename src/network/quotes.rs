use super::{
    now,
    schedule::{Request, Schedule},
    sleep, Duration, Market, Shared,
};
use crate::Coin;
use std::collections::BTreeMap;

#[derive(Default)]
struct Response {
    data: Vec<Coin>,
    holders: BTreeMap<String, u64>,
    rate: f64,
    coin: Option<Coin>,
}
impl Request {
    async fn fetch(&self, m: &Market, section: usize) -> Response {
        let mut response = Response::default();
        match self {
            Self::Fill(id) => response.coin = m.quote_fresh(id).await,
            Self::Focus(id) | Self::Watch(id) => response.coin = m.quote(id).await,
            Self::Rate => response.rate = m.sol_usd().await,
            Self::List { .. } if section != 0 => response.data = m.section(section).await,
            Self::List { sort: 3, .. } => (response.data, response.holders) = m.holder_rows().await,
            Self::List { sort, .. } => response.data = m.memes(*sort).await,
        }
        response
    }
    fn label(&self) -> &'static str {
        match self {
            Self::Fill(_) => "fill",
            Self::Rate => "rate",
            Self::Watch(_) => "watch",
            Self::Focus(_) => "quote",
            Self::List { .. } => "list",
        }
    }
}

pub(super) async fn quotes(app: &Shared, m: &Market, generation: u64) {
    let mut clock = Schedule::default();
    loop {
        sleep(Duration::from_millis(90)).await;
        let t = now();
        let (section, request) = {
            let mut a = app.lock().unwrap();
            if a.feed.session != generation || !a.feed.active {
                return;
            }
            let Some(request) = clock.next(&mut a, t) else {
                continue;
            };
            (a.feed.section, request)
        };
        let Response {
            data,
            holders,
            rate,
            coin,
        } = request.fetch(m, section).await;
        {
            let mut a = app.lock().unwrap();
            let f = &mut a.feed;
            if f.session != generation || !f.active {
                return;
            }
            let end = now();
            f.dirty = true;
            let ok = match request {
                Request::Rate => rate > 0.,
                Request::List { .. } => !data.is_empty(),
                _ => coin.is_some(),
            };
            diag!(
                "feed section={section} kind={} ms={} ok={} rows={} tracked={}",
                request.label(),
                end - t,
                ok as u8,
                data.len(),
                f.latest.len()
            );
            let fill = matches!(request, Request::Fill(_));
            let watching = matches!(request, Request::Watch(_));
            match request {
                Request::Watch(id) | Request::Fill(id) | Request::Focus(id) => {
                    if watching {
                        clock
                            .watch_at
                            .insert(id.clone(), end + if coin.is_none() { 30000 } else { 12000 });
                        clock.next_watch = end + 1400;
                    } else if !fill && f.focus != id {
                        continue;
                    }
                    if f.focus == id {
                        f.quote_failed = coin.is_none();
                        clock.focus_at = end + if f.quote_failed { 10000 } else { 3000 };
                    }
                    if let Some(c) = &coin {
                        f.apply_quote(c.clone(), end)
                    }
                    if fill {
                        if let Some(o) = f.order.take() {
                            f.result = Some((o, coin.unwrap_or_default()));
                        }
                    }
                }
                Request::Rate => {
                    f.update_rate(rate, end);
                    clock.rate_at = end + if f.rate_failed { 15000 } else { 60000 };
                }
                Request::List { slot, .. } => {
                    let selecting = a.tab == 0 && !a.detail && a.feed.slot() == slot;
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
                    f.update_listing(slot, data, holders, end);
                    if let Some(index) = selected
                        .and_then(|mint| f.listing().rows.iter().position(|row| row.mint == mint))
                    {
                        a.index = index
                    }
                }
            }
        }
        sleep(Duration::from_millis(310)).await;
    }
}
