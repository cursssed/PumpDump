use crate::app::App;
use crate::providers::spot;
use crate::ui::{theme::*, View};

use std::collections::BTreeSet;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

impl View {
    pub(in crate::ui) fn list(&self, app: &mut App, time: u64, visible: &mut BTreeSet<String>) {
        let portfolio = app.tab != 0;

        self.list_header(app, time, portfolio);
        let feed = &app.feed;
        let rows = app.items();
        app.index = app.index.min(rows.len().saturating_sub(1));
        if rows.is_empty() {
            if portfolio {
                self.label("No positions yet", 20., 314., 320., 20., WHITE, true, 1);
                self.label(
                    "Get SOL in Wallet, then open Coins",
                    10.,
                    353.,
                    340.,
                    15.,
                    MUTED,
                    false,
                    1,
                );
            } else {
                self.loading(feed, time);
            }
        }

        let start = app.index.saturating_sub(4);
        for (i, coin) in rows.iter().enumerate().skip(start).take(5) {
            let y = 151. + (i - start) as f32 * 88.;
            if app.index == i {
                self.ring(8., y, 344., 80., 18., 0x101914, 0x73c994);
            } else {
                self.fill(18., y + 83., 324., 1., 0., 0x202023);
            }
            if !spot(&coin.mint) {
                visible.insert(coin.mint.clone());
            }
            self.avatar(feed, coin, 21., y + 15.);

            let priced = !portfolio && app.feed.section != 0;

            self.asset_label(feed, coin, y, priced, portfolio);
            self.asset_value(app, coin, y, time, portfolio, priced);
        }
    }
    fn list_header(&self, app: &App, time: u64, portfolio: bool) {
        if portfolio {
            self.label("Portfolio", 16., 65., 161., SCREEN_TITLE, WHITE, true, 0);
            self.label(
                format!("{:.4} SOL", app.wallet.sol),
                174.,
                76.,
                168.,
                17.,
                MINT,
                true,
                2,
            );
        } else {
            for (i, label) in ["Coins", "Crypto", "Stocks"].into_iter().enumerate() {
                let x = 15. + 110. * i as f32;
                let active = i == app.feed.section;
                self.label(
                    label,
                    x,
                    67.,
                    110.,
                    19.,
                    if active { WHITE } else { MUTED },
                    true,
                    1,
                );
                if active {
                    self.fill(x + 22., 102., 66., 3., 1., WHITE);
                }
            }
        }

        let feed = &app.feed;
        let heading = if portfolio {
            "OPEN POSITIONS"
        } else {
            [
                "Market cap  ·  24h",
                "Price  ·  Since 00:00 UTC",
                "xStocks  ·  Price  ·  24h",
            ][feed.section]
        };
        if !portfolio && feed.section == 0 {
            for (i, (label, x, w)) in [
                ("Trending", 14., 86.),
                ("Movers", 102., 74.),
                ("New", 178., 49.),
                ("Most holders", 229., 117.),
            ]
            .into_iter()
            .enumerate()
            {
                let chosen = i == feed.sort;
                self.fill(x, 112., w, 30., 9., if chosen { 0x303438 } else { PANEL });
                self.label(
                    label,
                    x,
                    113.,
                    w,
                    14.,
                    if chosen { WHITE } else { MUTED },
                    true,
                    1,
                );
            }
        } else {
            self.label(heading, 15., 112., 220., 15., MUTED, false, 0);
            let age = if portfolio {
                "VALUE / P&L".to_string()
            } else if feed.listing().list_failed {
                "Offline".to_string()
            } else if feed.listing().list_at != 0 {
                format!(
                    "{}s ago",
                    time.saturating_sub(feed.listing().list_at) / 1000
                )
            } else {
                "Updating".to_string()
            };
            self.label(age, 233., 112., 110., 15., MUTED, false, 2);
        }
    }
    fn asset_label(
        &self,
        feed: &crate::Feed,
        coin: &crate::Coin,
        y: f32,
        priced: bool,
        portfolio: bool,
    ) {
        if priced {
            self.label(&coin.symbol, 78., y + 7., 88., 19., WHITE, true, 0);
            self.label(&coin.name, 78., y + 39., 144., 16., MUTED, false, 0);
            if let Some(h) = feed.history.get(&coin.mint).filter(|h| h.len() > 1) {
                let min = h.iter().copied().fold(f64::INFINITY, f64::min);
                let max = h.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let pt = |n: usize| {
                    (
                        165. + 45. * n as f32 / (h.len() - 1) as f32,
                        y + if min == max {
                            24.
                        } else {
                            36. - 23. * ((h[n] - min) / (max - min)) as f32
                        },
                    )
                };
                let mut pen = null_mut();
                unsafe {
                    GdipCreatePen1(color(tone(h[h.len() - 1] - h[0])), 2., UnitWorld, &mut pen);
                    for i in 1..h.len() {
                        let (x1, y1) = pt(i - 1);
                        let (x2, y2) = pt(i);
                        GdipDrawLine(self.graphics, pen, x1, y1, x2, y2);
                    }
                    GdipDeletePen(pen);
                }
            }
        } else {
            self.label(&coin.name, 78., y + 8., 140., 18., WHITE, true, 0);
            let subtitle = feed
                .holders
                .get(&coin.mint)
                .filter(|_| !portfolio && feed.sort == 3)
                .map(|&n| {
                    if n < 1000 {
                        format!("{n} holders")
                    } else {
                        format!("{} holders", short_num(n as f64))
                    }
                })
                .unwrap_or_else(|| coin.symbol.clone());
            self.label(subtitle, 78., y + 39., 143., 16., MUTED, false, 0);
        }
    }
    fn asset_value(
        &self,
        app: &App,
        coin: &crate::Coin,
        y: f32,
        time: u64,
        portfolio: bool,
        priced: bool,
    ) {
        let feed = &app.feed;
        let (value, change) = if portfolio {
            let position = &app.wallet.positions[&coin.mint];
            let value = coin.price * position.units;
            let entry = position.cost_sol * feed.rate;
            let change = if entry > 0. {
                (value / entry - 1.) * 100.
            } else {
                0.
            };
            (value, change)
        } else {
            (if priced { coin.price } else { coin.cap }, coin.change)
        };
        let stamp = feed.stamps.get(&coin.mint).copied().unwrap_or_default();
        let live = stamp != 0
            && time.saturating_sub(stamp) < 150_000
            && (portfolio || !feed.listing().list_failed);
        let dead = portfolio && feed.dead.contains(&coin.mint);
        let value = if dead {
            "$0.00".to_string()
        } else if priced {
            unit_price(value)
        } else if value > 0. {
            format!("${}", short_num(value))
        } else {
            "—".into()
        };
        self.label(
            &value,
            213.,
            y + 6.,
            124.,
            if value.len() > 9 { 18. } else { 20. },
            if live { WHITE } else { MUTED },
            true,
            2,
        );
        if dead {
            self.label("−100%  ·  No pool", 208., y + 41., 129., 13., RED, true, 2);
        } else if coin.price > 0. && (!portfolio || app.fresh()) && live {
            let (background, accent, prefix) = if change >= 0. {
                (0x10361e, MINT, "+")
            } else {
                (0x401820, RED, "")
            };
            self.fill(252., y + 41., 82., 26., 7., background);
            self.label(
                format!("{prefix}{change:.1}%"),
                252.,
                y + 41.,
                82.,
                if change.abs() > 999. { 13. } else { 15. },
                accent,
                true,
                1,
            );
        } else {
            self.label("Last known", 224., y + 41., 110., 13., MUTED, false, 2);
        }
    }
}
