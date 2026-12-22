//! Decide which request may start next, without network I/O or wall-clock reads.
use super::App;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq)]
pub(super) enum Request {
    Fill(String),
    Rate,
    Watch(String),
    Focus(String),
    List { slot: usize, sort: usize },
}

#[derive(Default)]
pub(super) struct Schedule {
    pub rate_at: u64,
    pub focus_at: u64,
    focus: String,
    pub watch_at: BTreeMap<String, u64>,
    pub next_watch: u64,
}

impl Schedule {
    pub fn next(&mut self, app: &mut App, t: u64) -> Option<Request> {
        let f = &mut app.feed;
        if self.focus != f.focus {
            self.focus.clone_from(&f.focus);
            self.focus_at = 0;
            f.quote_failed = false;
        }
        if let Some(order) = &f.order {
            return (t >= order.time + 1500).then(|| Request::Fill(order.mint.clone()));
        }
        if t >= self.rate_at {
            return Some(Request::Rate);
        }
        if !f.focus.is_empty() {
            return (t >= self.focus_at).then(|| Request::Focus(f.focus.clone()));
        }
        if app.tab == 1 && t >= self.next_watch {
            let due = |id: &&String| self.watch_at.get(*id).copied().unwrap_or_default();
            return app
                .wallet
                .positions
                .keys()
                .filter(|id| t >= due(id))
                .min_by_key(due)
                .cloned()
                .map(Request::Watch);
        }
        (app.tab == 0 && t >= f.listing().retry_at).then(|| Request::List {
            slot: f.slot(),
            sort: f.sort,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fills_preempt_rate_and_focus_blocks_listing() {
        let mut a = App::default();
        let mut clock = Schedule::default();
        a.feed.focus = "chart".into();
        a.feed.order = Some(crate::Order {
            mint: "buy".into(),
            time: 100,
            ..Default::default()
        });
        assert_eq!(clock.next(&mut a, 1599), None);
        assert_eq!(clock.next(&mut a, 1600), Some(Request::Fill("buy".into())));
        a.feed.order = None;
        assert_eq!(clock.next(&mut a, 1600), Some(Request::Rate));
        clock.rate_at = 60000;
        assert_eq!(
            clock.next(&mut a, 1601),
            Some(Request::Focus("chart".into()))
        );
        clock.focus_at = 4601;
        assert_eq!(clock.next(&mut a, 4600), None);
        a.feed.focus.clear();
        assert_eq!(
            clock.next(&mut a, 4600),
            Some(Request::List { slot: 0, sort: 0 })
        );
    }
}
