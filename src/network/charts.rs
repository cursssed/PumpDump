// History is never executable. Keep one live point after the provider's 5m closes.
use super::{now, sleep, Duration, Market, Shared};
use std::collections::{BTreeMap, VecDeque};
pub(super) async fn charts(app: &Shared, m: &Market, generation: u64) {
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
                    && t >= next[crate::providers::spot(id) as usize]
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
        let spot = crate::providers::spot(&id);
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
