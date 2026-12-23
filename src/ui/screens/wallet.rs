use crate::app::App;
use crate::now;
use crate::ui::{theme::*, View};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

impl View {
    pub(in crate::ui) fn wallet(&self, app: &App) {
        self.wallet_summary(app);
        if let Some(editor) = &app.editor {
            self.amount_editor(editor, app.deposit);
        } else {
            self.exchange_panel(app);
        }
    }
    fn wallet_summary(&self, app: &App) {
        let wallet = &app.wallet;
        let feed = &app.feed;
        let fresh = app.fresh();
        self.label("Wallet", 16., 69., 180., SCREEN_TITLE, WHITE, true, 0);
        self.label("BuckMe  ·  P2P", 192., 82., 149., META_SIZE, MUTED, true, 2);
        self.fill(15., 124., 330., 188., 22., 0x151723);
        self.fill(29., 141., 40., 40., 20., BLACK);
        for (i, c) in [0x55efba, 0x69c5ef, 0xa182ff].into_iter().enumerate() {
            let y = 151. + i as f32 * 7.;
            for j in 0..5 {
                let d = if i == 1 { j } else { 4 - j };
                self.fill(37. + d as f32, y + j as f32, 20., 1., 0., c);
            }
        }
        self.label("Solana", 78., 145., 156., 19., WHITE, true, 0);
        self.label(
            if fresh {
                format!("${:.2}", feed.rate)
            } else {
                "—".into()
            },
            25.,
            183.,
            178.,
            32.,
            MINT,
            true,
            0,
        );
        if fresh {
            let rates = &feed.rates;
            let first = rates.front().copied().unwrap_or(feed.rate);
            let pct = 100. * (feed.rate / first - 1.);
            let accent = tone(pct);
            if rates.len() > 1 {
                self.label(
                    format!("{pct:+.2}%"),
                    208.,
                    144.,
                    119.,
                    16.,
                    accent,
                    true,
                    2,
                );
                let low = rates.iter().copied().fold(f64::INFINITY, f64::min);
                let high = rates.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                let mut pen = null_mut();
                unsafe {
                    GdipCreatePen1(color(accent), 2.5, UnitWorld, &mut pen);
                    let xy = |i: usize| {
                        (
                            208. + 116. * i as f32 / (rates.len() - 1) as f32,
                            if high > low {
                                219. - 32. * ((rates[i] - low) / (high - low)) as f32
                            } else {
                                203.
                            },
                        )
                    };
                    for i in 1..rates.len() {
                        let (x, y) = xy(i - 1);
                        let (xx, yy) = xy(i);
                        GdipDrawLine(self.graphics, pen, x, y, xx, yy);
                    }
                    GdipDeletePen(pen);
                }
            } else {
                self.label("First quote", 193., 197., 135., META_SIZE, MUTED, false, 2);
            }
        }
        self.fill(30., 236., 298., 1., 0., 0x303241);
        self.label("BuckMe", 28., 245., 143., META_SIZE, MUTED, false, 0);
        self.label("SOL balance", 171., 245., 157., META_SIZE, MUTED, false, 2);
        self.label(
            app.bank
                .map_or_else(|| "Unavailable".into(), |usd| format!("${usd}")),
            27.,
            264.,
            147.,
            20.,
            WHITE,
            true,
            0,
        );
        self.label(
            format!("{:.4} SOL", wallet.sol),
            168.,
            264.,
            161.,
            19.,
            WHITE,
            true,
            2,
        );
    }
    fn amount_editor(&self, e: &crate::app::AmountEdit, deposit: bool) {
        self.fill(15., 329., 330., 247., 22., PANEL);
        self.label(
            if deposit {
                "Pay from BuckMe"
            } else {
                "Receive in BuckMe"
            },
            24.,
            346.,
            312.,
            19.,
            WHITE,
            true,
            1,
        );
        self.label(
            "USD   ·   Whole dollars",
            25.,
            378.,
            310.,
            15.,
            MUTED,
            false,
            1,
        );
        let digits = format!("{:09}", e.value);
        for (i, d) in digits.chars().enumerate() {
            let x = 33. + i as f32 * 32. + (i / 3) as f32 * 4.;
            let on = i + e.place == 8;
            self.fill(x, 419., 28., 46., 8., if on { MINT } else { BLACK });
            self.label(
                d.to_string(),
                x,
                425.,
                28.,
                22.,
                if on {
                    BLACK
                } else if i < 9 - e.value.to_string().len() {
                    0x53585c
                } else {
                    WHITE
                },
                true,
                1,
            );
        }
        self.label(
            "← →  Place     ↑ ↓  Digit     0–9  Type",
            19.,
            481.,
            322.,
            15.,
            MUTED,
            false,
            1,
        );
        self.label(
            if e.value == 0 {
                "Enter at least $1".into()
            } else {
                format!("Set amount   ·   ${}", e.value)
            },
            21.,
            522.,
            318.,
            18.,
            if e.value == 0 { MUTED } else { MINT },
            true,
            1,
        );
    }
    fn exchange_panel(&self, app: &App) {
        let fresh = app.fresh();
        self.setting(
            329.,
            "Direction",
            if app.deposit {
                "BuckMe → SOL"
            } else {
                "SOL → BuckMe"
            }
            .into(),
            app.profile_row == 0,
        );
        self.setting(
            396.,
            if app.exact.is_some() {
                "Exact USD"
            } else {
                "Use balance"
            },
            app.exact.map_or_else(
                || format!("{:.0}%", app.fraction() * 100.),
                |usd| format!("${usd}"),
            ),
            app.profile_row == 1,
        );
        let quote = app.exchange_quote();
        let (pay, receive): (String, String) = match quote {
            Some((usd, sol)) if app.deposit => (
                format!("Pay ${usd} from BuckMe"),
                format!("Buy SOL  ·  +{sol:.5}"),
            ),
            Some((usd, sol)) => (
                format!("Pay {sol:.5} SOL"),
                format!("Withdraw  ·  ${usd} to BuckMe"),
            ),
            None => (
                "".into(),
                if app.locked {
                    "Story account unavailable"
                } else if app.feed.order.is_some() || app.feed.result.is_some() {
                    "Order pending"
                } else if app.bank.is_none() {
                    "BuckMe unavailable"
                } else if !fresh {
                    "Waiting for rate"
                } else {
                    "Insufficient balance"
                }
                .into(),
            ),
        };
        self.label(pay, 15., 465., 330., 15., MUTED, true, 1);
        let selected = app.profile_row == 2;
        if selected {
            self.ring(12., 502., 336., 65., 21., BLACK, MINT);
        }
        self.fill(
            18.,
            508.,
            324.,
            53.,
            16.,
            if quote.is_none() {
                PANEL
            } else if selected {
                MINT
            } else {
                0x143126
            },
        );
        self.label(
            receive,
            18.,
            518.,
            324.,
            19.,
            if quote.is_none() {
                MUTED
            } else if selected {
                BLACK
            } else {
                MINT
            },
            true,
            1,
        );
        if let Some((usd, _)) = app.receipt.filter(|(_, until)| now() < *until) {
            self.ring(15., 124., 330., 108., 22., 0x102a21, MINT);
            self.fill(29., 142., 38., 38., 19., MINT);
            self.label("↓", 29., 141., 38., 23., BLACK, true, 1);
            self.label("BuckMe  ·  Received", 77., 148., 251., 16., WHITE, true, 0);
            self.label(format!("+${usd}"), 28., 180., 299., 25., MINT, true, 0);
        }
    }
}
