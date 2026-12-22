use crate::app::App;
use crate::ui::{theme::*, View};

use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

impl View {
    pub(in crate::ui) fn profile(&self, app: &App) {
        self.pnl_summary(app);
        self.profile_tabs(app);
        if app.presets {
            self.quick_orders(app);
        } else {
            self.trade_history(app);
        }
    }
    fn pnl_summary(&self, app: &App) {
        let w = &app.wallet;
        self.label("Profile", 16., 69., 180., SCREEN_TITLE, WHITE, true, 0);
        self.label(
            format!("{} open", w.positions.len()),
            190.,
            81.,
            150.,
            15.,
            MUTED,
            true,
            2,
        );
        self.fill(15., 125., 330., 165., 20., 0x141719);
        self.label("Realized P&L", 29., 139., 156., 15., MUTED, true, 0);
        let pnl = w.realized_sol;
        let accent = tone(pnl);
        let amount = if pnl.abs() < 100. {
            format!("{pnl:+.5} SOL")
        } else {
            format!(
                "{}{} SOL",
                if pnl < 0. { "−" } else { "+" },
                short_num(pnl.abs())
            )
        };
        self.label(amount, 27., 158., 193., 23., accent, true, 0);
        // Work backwards from the lifetime total to keep older sales in the baseline.
        let mut points = vec![pnl];
        let mut running = pnl;
        for sale in w.history.iter().rev().filter(|t| !t.buy) {
            running -= sale.pnl_sol;
            points.push(running);
        }
        let sales = points.len() - 1;
        let wins = w
            .history
            .iter()
            .filter(|t| !t.buy && t.pnl_sol > 0.)
            .count();
        self.label("Win rate", 218., 139., 109., 15., MUTED, true, 2);
        let win = if sales == 0 {
            "—".to_string()
        } else {
            format!("{:.0}%", 100. * wins as f64 / sales as f64)
        };
        self.label(win, 220., 158., 107., 22., WHITE, true, 2);
        let lo = points.iter().copied().fold(pnl, f64::min);
        let hi = points.iter().copied().fold(pnl, f64::max);
        if points.len() == 1 {
            points.push(pnl);
        }
        let xy = |i: usize| {
            let x = 325. - 295. * i as f32 / (points.len() - 1) as f32;
            let y = if hi > lo {
                272. - 67. * ((points[i] - lo) / (hi - lo)) as f32
            } else {
                238.
            };
            (x, y)
        };
        for row in 0..3 {
            for i in 0..30 {
                self.fill(
                    30. + i as f32 * 10.,
                    205. + row as f32 * 33.,
                    2.,
                    2.,
                    1.,
                    0x383c41,
                );
            }
        }
        let mut pen = null_mut();
        unsafe {
            GdipCreatePen1(color(accent), 2., UnitWorld, &mut pen);
            for i in 1..points.len() {
                let (x, y) = xy(i - 1);
                let (xx, yy) = xy(i);
                GdipDrawLine(self.graphics, pen, x, y, xx, yy);
            }
            GdipDeletePen(pen);
        }
        let (x, y) = xy(0);
        self.fill(
            x - 6.,
            y - 6.,
            12.,
            12.,
            6.,
            if pnl < 0. { 0x552735 } else { 0x214937 },
        );
        self.fill(x - 3., y - 3., 6., 6., 3., accent);
    }
    fn profile_tabs(&self, app: &App) {
        if app.profile_row == 0 {
            self.ring(12., 304., 336., 52., 17., BLACK, MINT);
        }
        for (i, title) in ["Trade history", "Quick orders"].into_iter().enumerate() {
            let active = app.presets == (i == 1);
            let x = 18. + 162. * i as f32;
            self.label(
                title,
                x,
                315.,
                162.,
                16.,
                if active { WHITE } else { MUTED },
                true,
                1,
            );
            if active {
                self.fill(x + 46., 345., 70., 3., 1., MINT);
            }
        }
    }
    fn quick_orders(&self, app: &App) {
        self.setting(
            379.,
            "Buy amount",
            format!("{:.2} SOL", app.amount()),
            app.profile_row == 1,
        );
        self.setting(
            452.,
            "Sell portion",
            format!("{}%", App::PERCENTS[app.ask]),
            app.profile_row == 2,
        );
        self.label(
            "Applies to every coin",
            20.,
            541.,
            320.,
            16.,
            WHITE,
            true,
            1,
        );
        self.label(
            "Change size on the chart with ↑ ↓",
            12.,
            574.,
            336.,
            15.,
            MUTED,
            false,
            1,
        );
    }
    fn trade_history(&self, app: &App) {
        let w = &app.wallet;
        if w.history.is_empty() {
            self.label("No trades yet", 18., 383., 324., 22., WHITE, true, 1);
            self.label(
                "Filled orders will appear here.",
                18.,
                422.,
                324.,
                15.,
                MUTED,
                false,
                1,
            );
            return;
        }
        let start = app.profile_row.saturating_sub(3);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        for (i, t) in w.history.iter().rev().enumerate().skip(start).take(3) {
            let y = 364. + (i - start) as f32 * 74.;
            if i + 1 == app.profile_row {
                self.ring(11., y, 338., 69., 15., 0x101c19, MINT);
            } else {
                self.fill(18., y + 70., 324., 1., 0., 0x242528);
            }
            let (side, col, bg) = if t.buy {
                ("BUY", MINT, 0x113525)
            } else {
                ("SELL", RED, 0x391820)
            };
            self.fill(21., y + 10., 49., 23., 7., bg);
            self.label(side, 21., y + 10., 49., 13., col, true, 1);
            self.label(&t.symbol, 76., y + 6., 114., 17., WHITE, true, 0);
            self.label(
                format!("{:.5} SOL", t.sol),
                187.,
                y + 7.,
                149.,
                16.,
                WHITE,
                true,
                2,
            );
            let age = now.saturating_sub(t.time);
            let ago = match age {
                0..60 => "<1m".into(),
                60..3600 => format!("{}m", age / 60),
                3600..86400 => format!("{}h", age / 3600),
                _ => format!("{}d", age / 86400),
            };
            self.label(
                format!("{} ago  ·  {}", ago, short_num(t.units)),
                21.,
                y + 38.,
                168.,
                META_SIZE,
                MUTED,
                false,
                0,
            );
            let (pnl, c) = if t.buy {
                ("Entry".into(), MUTED)
            } else {
                (format!("{:+.5} SOL", t.pnl_sol), tone(t.pnl_sol))
            };
            self.label(pnl, 184., y + 36., 152., 15., c, true, 2);
        }
    }
}
