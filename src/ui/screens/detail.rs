use crate::app::App;
use crate::providers::spot;
use crate::providers::stock;
use crate::ui::{theme::*, View};
use std::collections::BTreeSet;

use crate::{Coin, Feed};

impl View {
    pub(in crate::ui) fn detail(&self, app: &App, time: u64, visible: &mut BTreeSet<String>) {
        let feed = &app.feed;
        let Some(coin) = feed.latest.get(&feed.focus) else {
            return;
        };
        if !spot(&coin.mint) {
            visible.insert(coin.mint.clone());
        }

        self.instrument(feed, coin, time);
        self.price_chart(feed, coin);
        self.position(app, coin, time);
        self.trade_buttons(app, coin);
    }
    fn instrument(&self, feed: &Feed, coin: &Coin, time: u64) {
        self.avatar(feed, coin, 18., 80.);
        self.label(&coin.symbol, 76., 73., 148., 19., WHITE, true, 0);
        let start: String = coin.mint.chars().take(5).collect();
        let end: String = coin
            .mint
            .chars()
            .skip(coin.mint.chars().count().saturating_sub(4))
            .collect();
        self.label(
            if spot(&coin.mint) {
                format!("{} / USD", coin.symbol)
            } else {
                format!("{start}…{end}")
            },
            76.,
            105.,
            143.,
            META_SIZE,
            MUTED,
            false,
            0,
        );
        self.label(
            if spot(&coin.mint) || stock(&coin.mint) {
                format!("{:+.2}%", coin.change)
            } else {
                format!("${}", short_num(coin.cap))
            },
            217.,
            78.,
            126.,
            18.,
            WHITE,
            true,
            2,
        );
        self.label(
            if spot(&coin.mint) {
                "DAY UTC"
            } else if stock(&coin.mint) {
                "24H"
            } else {
                "MKT CAP"
            },
            218.,
            107.,
            125.,
            12.,
            MUTED,
            true,
            2,
        );
        let digits = if (spot(&coin.mint) || stock(&coin.mint)) && coin.price >= 1. {
            2
        } else if coin.price < 0.001 {
            9
        } else {
            6
        };
        self.label(
            if spot(&coin.mint) || stock(&coin.mint) {
                unit_price(coin.price)
            } else {
                format!("${:.digits$}", coin.price)
            },
            15.,
            148.,
            244.,
            24.,
            WHITE,
            true,
            0,
        );
        let stamp = feed.stamps.get(&coin.mint).copied().unwrap_or_default();
        let age = if stamp == 0 {
            "Sync".into()
        } else {
            format!("{}s ago", time.saturating_sub(stamp) / 1000)
        };
        self.label(age, 244., 157., 98., 14., MUTED, false, 2);
    }
    fn position(&self, app: &App, coin: &Coin, time: u64) {
        let feed = &app.feed;
        let stamp = feed.stamps.get(&coin.mint).copied().unwrap_or_default();

        if let Some(pos) = app.wallet.positions.get(&coin.mint) {
            self.fill(14., 390., 332., 94., 16., PANEL);
            self.label("Open position", 24., 396., 162., META_SIZE, MINT, true, 0);
            self.label("P&L", 194., 396., 140., META_SIZE, MUTED, true, 2);
            let value = coin.price * pos.units;
            let cost = pos.cost_sol * feed.rate;
            let live = stamp != 0
                && time.saturating_sub(stamp) <= 20_000
                && !feed.quote_failed
                && app.fresh()
                && (value > 0. || feed.dead.contains(&coin.mint))
                && cost > 0.;
            self.label(
                if feed.dead.contains(&coin.mint) {
                    "$0.00".into()
                } else if value > 0. {
                    format!("${}", short_num(value))
                } else {
                    "—".into()
                },
                23.,
                418.,
                151.,
                21.,
                WHITE,
                true,
                0,
            );
            self.label(
                format!("{} {}", short_num(pos.units), coin.symbol),
                24.,
                452.,
                181.,
                META_SIZE,
                MUTED,
                false,
                0,
            );
            if live {
                let delta = value - cost;
                let sign = if delta < 0. { "−" } else { "+" };
                let color = tone(delta);
                let amt = if delta.abs() < 0.01 {
                    format!("{:.4}", delta.abs())
                } else {
                    short_num(delta.abs())
                };
                self.label(
                    format!("{sign}${amt}"),
                    175.,
                    418.,
                    159.,
                    21.,
                    color,
                    true,
                    2,
                );
                self.label(
                    format!("{:+.2}%", 100. * delta / cost),
                    204.,
                    452.,
                    130.,
                    14.,
                    color,
                    true,
                    2,
                );
            } else {
                self.label("Last known", 183., 425., 150., 15., MUTED, true, 2);
            }
        } else {
            self.label("Available", 19., 427., 145., 16., MUTED, true, 0);
            self.label(
                format!("{:.4} SOL", app.wallet.sol),
                164.,
                427.,
                176.,
                16.,
                WHITE,
                true,
                2,
            );
        }
    }
    fn trade_buttons(&self, app: &App, coin: &Coin) {
        let feed = &app.feed;
        if feed.dead.contains(&coin.mint) {
            self.fill(14., 497., 332., 71., 15., PANEL);
            self.label("Trading paused", 14., 505., 332., 18., WHITE, true, 1);
            self.label("No liquidity", 14., 535., 332., 15., RED, true, 1);
            return;
        }
        let toggle = app.mode_focus;
        if toggle {
            self.ring(9., 491., 83., 83., 20., BLACK, MINT);
        }
        self.fill(15., 497., 71., 71., 15., if toggle { MINT } else { PANEL });
        let ink = if toggle { BLACK } else { MINT };
        self.label(
            if app.percent() { "%" } else { "SOL" },
            15.,
            500.,
            71.,
            20.,
            ink,
            true,
            1,
        );
        self.label("⇄", 15., 527., 71., 22., ink, true, 1);
        for (i, (side, accent)) in [("Buy", MINT), ("Sell", RED)].into_iter().enumerate() {
            let x = 98. + i as f32 * 129.;
            let selected = !toggle && app.buy == (i == 0);
            if selected {
                self.ring(x - 6., 491., 129., 83., 20., BLACK, accent);
            }
            self.fill(
                x,
                497.,
                117.,
                71.,
                15.,
                if selected { accent } else { PANEL },
            );
            self.label(
                side,
                x,
                500.,
                117.,
                21.,
                if selected { BLACK } else { WHITE },
                true,
                1,
            );
            let amount = app.size_label(i == 0);
            let font = if amount.len() > 9 { 14. } else { 16. };
            self.label(
                amount,
                x,
                534.,
                117.,
                font,
                if selected { BLACK } else { MUTED },
                true,
                1,
            );
        }
    }
}
