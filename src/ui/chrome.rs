use crate::app::App;
use crate::ui::{theme::*, View};
use crate::Feed;

use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

impl View {
    pub(in crate::ui) fn nav(&self, tab: usize) {
        self.fill(21., 642., 318., 64., 32., 0x303034);
        self.fill(22., 643., 316., 62., 31., 0x141416);
        let graphics = self.graphics;
        for (i, label) in ["Coins", "Portfolio", "Profile", "Wallet"]
            .into_iter()
            .enumerate()
        {
            let x = 63. + i as f32 * 78.;
            let on = i == tab;
            if on {
                self.fill(x - 38., 647., 76., 54., 27., 0x333438);
            }
            let fg = if on { WHITE } else { 0xb1b1b8 };
            let mut pen = null_mut();
            unsafe {
                GdipCreatePen1(color(fg), 2.1, UnitWorld, &mut pen);
                GdipSetPenLineJoin(pen, LineJoinRound);
                match i {
                    0 => {
                        let mut state = 0;
                        GdipSaveGraphics(graphics, &mut state);
                        GdipTranslateWorldTransform(graphics, x, 664., MatrixOrderPrepend);
                        GdipRotateWorldTransform(graphics, -43., MatrixOrderPrepend);
                        GdipDrawArc(graphics, pen, -12., -6., 12., 12., 90., 180.);
                        GdipDrawArc(graphics, pen, 0., -6., 12., 12., -90., 180.);
                        GdipDrawLine(graphics, pen, -6., -6., 6., -6.);
                        GdipDrawLine(graphics, pen, -6., 6., 6., 6.);
                        GdipDrawLine(graphics, pen, 0., -6., 0., 6.);
                        GdipRestoreGraphics(graphics, state);
                    }
                    1 => {
                        for (n, h) in [9., 15., 20.].into_iter().enumerate() {
                            self.fill(x - 10. + n as f32 * 8., 674. - h, 5., h, 2., fg);
                        }
                    }
                    3 => {
                        GdipDrawRectangle(graphics, pen, x - 10., 656., 20., 16.);
                        self.fill(x + 2., 661., 10., 7., 3., fg);
                        self.fill(x + 4., 663., 3., 3., 1., BLACK);
                        GdipDrawLine(graphics, pen, x - 9., 659., x + 9., 659.);
                    }
                    _ => {
                        GdipDrawEllipse(graphics, pen, x - 5., 653., 10., 10.);
                        GdipDrawArc(graphics, pen, x - 10., 666., 20., 12., 180., 180.);
                    }
                }
                GdipDeletePen(pen);
            }
            self.label(
                label,
                x - 45.,
                675.,
                90.,
                13.,
                if on { WHITE } else { fg },
                true,
                1,
            );
        }
    }

    pub(in crate::ui) fn loading(&self, feed: &Feed, time: u64) {
        if feed.listing().list_failed {
            self.fill(147., 243., 66., 66., 33., 0x321d26);
            self.label("!", 147., 249., 66., 31., RED, true, 1);
            let failure = if feed.rate_failed {
                "Connection unavailable"
            } else {
                "Market unavailable"
            };
            self.label(failure, 10., 323., 340., 21., WHITE, true, 1);
            self.label(
                "Check your connection or service access.",
                8.,
                367.,
                344.,
                META_SIZE,
                MUTED,
                false,
                1,
            );
            self.label(
                "Your wallet is saved locally.",
                8.,
                392.,
                344.,
                META_SIZE,
                MUTED,
                false,
                1,
            );
            let retry = feed.listing().retry_at.saturating_sub(time).div_ceil(1000);
            self.label(
                format!("Retry in {retry}s"),
                10.,
                447.,
                340.,
                16.,
                MINT,
                true,
                1,
            );
            return;
        }

        for i in 0..5 {
            let y = 146. + i as f32 * 87.;
            let shade = 31 + (10. * (time as f64 / 235. - i as f64 * 0.76).sin()) as i32;
            let rgb = 0x010101 * shade as u32 + 0x000103;
            self.fill(18., y, 54., 54., 15., rgb);
            self.fill(86., y + 6., 115. - (i % 3) as f32 * 17., 16., 7., rgb);
            self.fill(86., y + 36., 62., 11., 5., rgb);
            self.fill(259., y + 7., 81., 18., 8., rgb);
            self.fill(282., y + 36., 58., 14., 6., rgb);
        }
    }

    pub(in crate::ui) fn status(&self, app: &App, time: u64) {
        let feed = &app.feed;
        let info = if app.editor.is_some() {
            "Apply amount to review transfer"
        } else if app.locked && time < app.until {
            &app.notice
        } else if app.locked {
            "Story account unavailable"
        } else if feed.order.is_some() || feed.result.is_some() {
            "Order pending…"
        } else if time < app.until {
            &app.notice
        } else if app.unsaved {
            "Settings in memory only"
        } else if app.detail && feed.dead.contains(&feed.focus) {
            "Back  ·  Return to list"
        } else if app.detail && feed.quote_failed {
            "Price unavailable · retrying"
        } else if feed.rate_failed {
            "SOL/USD offline · trades paused"
        } else if !app.detail && app.tab == 2 {
            if app.profile_row == 0 {
                "Select  ·  Switch section"
            } else if app.presets {
                "Select  ·  Change value"
            } else {
                "↑ ↓   Trade history"
            }
        } else if !app.detail && app.tab == 3 {
            match app.profile_row {
                0 => "↓  Choose amount    ·    Space / Y  Exact $",
                1 if app.exact.is_some() => "↓  Review transfer    ·    Space / Y  Use %",
                1 => "↓  Review transfer    ·    Space / Y  Exact $",
                _ if app.exchange_quote().is_none() => "↑  Change amount",
                _ if app.deposit => "Confirm to pay from BuckMe",
                _ => "Confirm to send funds to BuckMe",
            }
        } else if app.detail {
            if app.mode_focus {
                if app.percent() {
                    "Select to switch both orders to SOL"
                } else {
                    "Select to switch both orders to %"
                }
            } else {
                "↑ ↓  Size    ·    ← →  Side    ·    Space / Y  SOL / %"
            }
        } else if app.tab == 1 {
            "Open a position to sell"
        } else if feed.listing().list_failed {
            "Market unavailable · retrying"
        } else if feed.listing().list_at == 0 {
            "Updating quotes…"
        } else if feed.section == 0 {
            "Space / Y   Sort     ·     Tab / RB   Market"
        } else {
            "Tab   ·   LB / RB     Switch market"
        };
        let alert = feed.rate_failed || feed.quote_failed || app.locked || app.unsaved;
        self.label(
            info,
            7.,
            593.,
            346.,
            META_SIZE,
            if alert { RED } else { MUTED },
            false,
            1,
        );
        let hint = if app.editor.is_some() {
            "Shift / A  Apply    ·    R / B  Cancel"
        } else if app.detail {
            "Shift / A Select   ·   R / B Back (hold to exit)"
        } else if app.tab == 3 {
            match app.profile_row {
                0 => "Shift / A  Switch direction    ·    R / B  Close",
                1 if app.exact.is_some() => "Shift / A  Edit amount    ·    R / B  Close",
                1 => "Shift / A  Change %    ·    R / B  Close",
                _ => "Shift / A  Confirm    ·    R / B  Close",
            }
        } else {
            "← → Tabs   ·   Shift / A Select   ·   R / B Close"
        };
        self.label(hint, 7., 615., 346., META_SIZE, MUTED, false, 1);
    }
}
