use std::collections::BTreeSet;
use std::ptr::null_mut;

use windows_sys::core::w;
use windows_sys::Win32::Graphics::GdiPlus::*;

use crate::{model::App, now, Coin, Feed};

pub const WIDTH: i32 = 360;
pub const HEIGHT: i32 = 720;
pub const PARGB32: i32 = 0x000e200b;

const BLACK: u32 = 0x090a0b;
const WHITE: u32 = 0xf5f6f7;
const MUTED: u32 = 0x96979f;
const MINT: u32 = 0x87efaf;
const RED: u32 = 0xff6480;
const PANEL: u32 = 0x181a1d;

fn short_num(value: f64) -> String {
    if value >= 1e9 {
        format!("{:.1}B", value / 1e9)
    } else if value >= 1e6 {
        format!("{:.1}M", value / 1e6)
    } else if value >= 1e3 {
        format!("{:.1}K", value / 1e3)
    } else {
        format!("{value:.2}")
    }
}

fn color(rgb: u32) -> u32 {
    0xff000000 | rgb
}

struct View {
    graphics: *mut GpGraphics,
    family: *mut GpFontFamily,
    format: *mut GpStringFormat,
}

impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteStringFormat(self.format);
            GdipDeleteFontFamily(self.family);
            GdipDeleteGraphics(self.graphics);
        }
    }
}

fn rounded_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> *mut GpPath {
    let mut path = null_mut();
    let diameter = 2. * radius;
    unsafe {
        GdipCreatePath(FillModeAlternate, &mut path);
        for (x, y, angle) in [
            (x, y, 180.),
            (x + w - diameter, y, 270.),
            (x + w - diameter, y + h - diameter, 0.),
            (x, y + h - diameter, 90.),
        ] {
            GdipAddPathArc(path, x, y, diameter, diameter, angle, 90.);
        }
        GdipClosePathFigure(path);
    }
    path
}

impl View {
    fn new(bitmap: *mut GpBitmap) -> Self {
        let mut view = Self {
            graphics: null_mut(),
            family: null_mut(),
            format: null_mut(),
        };
        unsafe {
            GdipGetImageGraphicsContext(bitmap.cast(), &mut view.graphics);
            GdipCreateFontFamilyFromName(w!("Segoe UI"), null_mut(), &mut view.family);
            GdipCreateStringFormat(StringFormatFlagsNoWrap, 0, &mut view.format);
            GdipSetStringFormatLineAlign(view.format, StringAlignmentCenter);
            GdipSetStringFormatTrimming(view.format, StringTrimmingEllipsisCharacter);
            GdipSetSmoothingMode(view.graphics, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(view.graphics, TextRenderingHintAntiAliasGridFit);
            GdipGraphicsClear(view.graphics, color(BLACK));
        }
        view
    }

    fn fill(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, rgb: u32) {
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(color(rgb), &mut brush);
            if radius == 0. {
                GdipFillRectangle(self.graphics, brush.cast(), x, y, w, h);
            } else {
                let path = rounded_path(x, y, w, h, radius);
                GdipFillPath(self.graphics, brush.cast(), path);
                GdipDeletePath(path);
            }
            GdipDeleteBrush(brush.cast());
        }
    }

    fn label(
        &self,
        value: impl AsRef<str>,
        x: f32,
        y: f32,
        w: f32,
        size: f32,
        rgb: u32,
        bold: bool,
        align: StringAlignment,
    ) {
        let value: Vec<u16> = value.as_ref().encode_utf16().collect();
        if value.is_empty() {
            return;
        }
        let bounds = RectF {
            X: x,
            Y: y,
            Width: w,
            Height: size * 1.65,
        };
        let mut font = null_mut();
        let mut brush = null_mut();
        unsafe {
            let style = if bold {
                FontStyleBold
            } else {
                FontStyleRegular
            };
            GdipCreateFont(self.family, size, style, UnitPixel, &mut font);
            GdipCreateSolidFill(color(rgb), &mut brush);
            GdipSetStringFormatAlign(self.format, align);
            GdipDrawString(
                self.graphics,
                value.as_ptr(),
                value.len() as i32,
                font,
                &bounds,
                self.format,
                brush.cast(),
            );
            GdipDeleteBrush(brush.cast());
            GdipDeleteFont(font);
        }
    }

    fn ring(&self, x: f32, y: f32, w: f32, h: f32, radius: f32, background: u32, accent: u32) {
        self.fill(x, y, w, h, radius, 0x243b33);
        self.fill(x + 1., y + 1., w - 2., h - 2., radius - 1., accent);
        self.fill(x + 2.6, y + 2.6, w - 5.2, h - 5.2, radius - 2.6, background);
    }

    fn image(&self, pixels: &[u8], side: i32, x: f32, y: f32, size: f32, clip_radius: f32) {
        if pixels.len() != (side * side * 4) as usize {
            return;
        }
        let mut bitmap = null_mut();
        unsafe {
            if GdipCreateBitmapFromScan0(
                side,
                side,
                side * 4,
                PARGB32,
                pixels.as_ptr(),
                &mut bitmap,
            ) != Ok
            {
                return;
            }
            let mut state = 0;
            GdipSaveGraphics(self.graphics, &mut state);
            if clip_radius > 0. {
                let path = rounded_path(x, y, size, size, clip_radius);
                GdipSetClipPath(self.graphics, path, CombineModeReplace);
                GdipDeletePath(path);
            }
            GdipDrawImageRect(self.graphics, bitmap.cast(), x, y, size, size);
            GdipRestoreGraphics(self.graphics, state);
            GdipDisposeImage(bitmap.cast());
        }
    }

    fn avatar(&self, feed: &Feed, coin: &Coin, x: f32, y: f32) {
        self.fill(x, y, 48., 48., 13., 0x24282c);
        if let Some(icon) = feed
            .icons
            .get(&coin.mint)
            .filter(|icon| icon.len() == 48 * 48 * 4)
        {
            self.image(icon, 48, x, y, 48., 11.);
        } else {
            let initials: String = coin.symbol.chars().take(2).collect();
            self.label(initials, x, y + 8., 48., 18., MINT, true, 1);
        }
        self.fill(x + 33., y + 33., 19., 19., 9., BLACK);
        for (i, rgb) in [MINT, 0x52bbf9, 0xab81ff].into_iter().enumerate() {
            self.fill(x + 37., y + 37. + i as f32 * 4., 11., 2., 1., rgb);
        }
    }

    fn nav(&self, tab: usize) {
        self.fill(21., 642., 318., 64., 32., 0x303034);
        self.fill(22., 643., 316., 62., 31., 0x141416);
        let graphics = self.graphics;
        for (i, label) in ["Coins", "Portfolio", "Profile"].into_iter().enumerate() {
            let x = 80. + i as f32 * 100.;
            let on = i == tab;
            if on {
                self.fill(x - 45., 647., 90., 54., 27., 0x343538);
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
                677.,
                90.,
                12.,
                if on { MINT } else { fg },
                true,
                1,
            );
        }
    }

    fn loading(&self, feed: &Feed, time: u64) {
        if feed.list_failed {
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
                14.,
                MUTED,
                false,
                1,
            );
            self.label(
                "Your wallet is saved locally.",
                8.,
                392.,
                344.,
                14.,
                MUTED,
                false,
                1,
            );
            let retry = feed.retry_at.saturating_sub(time).div_ceil(1000);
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

    fn profile(&self, app: &App) {
        let wallet = &app.wallet;
        let feed = &app.feed;
        let fresh = app.fresh();
        self.label("Profile", 16., 65., 215., 29., WHITE, true, 0);
        self.label("Local wallet", 197., 84., 144., 14., MUTED, false, 2);
        self.fill(15., 129., 330., 116., 22., 0x10251f);
        self.label("Cash balance", 31., 145., 151., 14., 0xa0c9b8, false, 0);
        self.label("Solana", 181., 145., 148., 14., 0xa0c9b8, false, 2);
        self.label(
            format!("${:.2}", wallet.usd),
            29.,
            172.,
            153.,
            22.,
            WHITE,
            true,
            0,
        );
        self.label(
            format!("{:.4} SOL", wallet.sol),
            179.,
            172.,
            150.,
            20.,
            MINT,
            true,
            2,
        );
        let rate = if fresh {
            format!("1 SOL  =  ${:.2}", feed.rate)
        } else if feed.rate_failed {
            "SOL/USD offline".to_string()
        } else {
            "Updating SOL/USD…".to_string()
        };
        self.label(rate, 31., 210., 292., 13., MUTED, false, 0);
        if app.profile_row == 0 {
            self.ring(13., 266., 334., 55., 18., PANEL, MINT);
        }
        for (i, section) in ["SOL wallet", "Quick orders"].into_iter().enumerate() {
            let offset = i as f32 * 162.;
            let selected = app.presets == (i == 1);
            self.label(
                section,
                19. + offset,
                276.,
                160.,
                17.,
                if selected { WHITE } else { MUTED },
                true,
                1,
            );
            if selected {
                self.fill(50. + offset, 310., 96., 3., 1., MINT);
            }
        }
        for i in 1..=2 {
            let y = 284. + i as f32 * 63.;
            if app.profile_row == i {
                self.ring(15., y, 330., 56., 16., 0x101c19, MINT);
            } else {
                self.fill(15., y, 330., 56., 16., PANEL);
            }
            let (label, value) = match (app.presets, i) {
                (true, 1) => ("Buy amount", format!("{:.2} SOL", app.amount())),
                (true, _) => ("Sell portion", format!("{}%", App::PERCENTS[app.ask])),
                (false, 1) => (
                    "Direction",
                    if app.deposit {
                        "USD → SOL"
                    } else {
                        "SOL → USD"
                    }
                    .into(),
                ),
                (false, _) => ("Use balance", format!("{:.0}%", app.fraction() * 100.)),
            };
            self.label(label, 30., y + 14., 131., 16., WHITE, true, 0);
            self.label(
                format!("{value}  ›"),
                159.,
                y + 13.,
                170.,
                17.,
                MINT,
                true,
                2,
            );
        }

        if app.presets {
            self.label(
                "Applied automatically to every coin.",
                10.,
                494.,
                340.,
                15.,
                MUTED,
                false,
                1,
            );
            self.label(
                "↑ ↓ on a chart also updates these sizes.",
                10.,
                520.,
                340.,
                14.,
                MUTED,
                false,
                1,
            );
        } else {
            if app.profile_row == 3 {
                self.ring(12., 502., 336., 65., 21., BLACK, MINT);
            }
            self.fill(18., 508., 324., 53., 16., if fresh { MINT } else { PANEL });
            let receive: String = if !fresh {
                "Waiting for rate".into()
            } else if app.deposit {
                format!("Get {:.4} SOL", wallet.usd * app.fraction() / feed.rate)
            } else {
                format!("Get ${:.2}", wallet.sol * app.fraction() * feed.rate)
            };
            self.label(
                receive,
                18.,
                518.,
                324.,
                19.,
                if fresh { BLACK } else { MUTED },
                true,
                1,
            );
        }
    }

    fn list(&self, app: &mut App, time: u64, visible: &mut BTreeSet<String>) {
        let portfolio = app.tab != 0;
        self.label(
            if portfolio { "Portfolio" } else { "Coins" },
            16.,
            65.,
            161.,
            28.,
            WHITE,
            true,
            0,
        );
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
        let rows = app.items();
        app.index = app.index.min(rows.len().saturating_sub(1));
        let feed = &app.feed;
        let heading = if portfolio {
            "OPEN POSITIONS"
        } else {
            "PUMP.FUN   /   MCAP · 24H"
        };
        self.label(heading, 16., 113., 218., 13., MUTED, true, 0);
        let age = if portfolio {
            "VALUE / P&L".to_string()
        } else if feed.list_failed {
            "Offline".to_string()
        } else if feed.list_at != 0 {
            format!("{}s ago", time.saturating_sub(feed.list_at) / 1000)
        } else {
            "Updating".to_string()
        };
        self.label(age, 233., 112., 110., 13., MUTED, true, 2);
        if rows.is_empty() {
            if portfolio {
                self.label("No positions yet", 20., 314., 320., 20., WHITE, true, 1);
                self.label(
                    "Get SOL in Profile, then open Coins",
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
                self.ring(9., y, 342., 80., 19., 0x101c19, MINT);
            } else {
                self.fill(18., y + 83., 324., 1., 0., 0x202023);
            }
            visible.insert(coin.mint.clone());
            self.avatar(feed, coin, 21., y + 15.);
            self.label(&coin.name, 80., y + 9., 149., 17., WHITE, true, 0);
            self.label(&coin.symbol, 80., y + 40., 148., 14., MUTED, false, 0);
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
                (coin.cap, coin.change)
            };
            let stamp = feed.stamps.get(&coin.mint).copied().unwrap_or_default();
            let live = stamp != 0 && time.saturating_sub(stamp) < 150_000 && !feed.list_failed;
            let value = if value > 0. {
                format!("${}", short_num(value))
            } else {
                "—".into()
            };
            self.label(
                value,
                227.,
                y + 8.,
                108.,
                18.,
                if live { WHITE } else { MUTED },
                true,
                2,
            );
            if coin.price > 0. && (!portfolio || app.fresh()) && live {
                let (background, accent, prefix) = if change >= 0. {
                    (0x10361e, MINT, "+")
                } else {
                    (0x401820, RED, "")
                };
                self.fill(248., y + 42., 87., 24., 7., background);
                self.label(
                    format!("{prefix}{change:.1}%"),
                    248.,
                    y + 42.,
                    87.,
                    14.,
                    accent,
                    true,
                    1,
                );
            } else {
                self.label("Last known", 224., y + 41., 110., 13., MUTED, false, 2);
            }
        }
    }

    fn detail(&self, app: &App, time: u64, visible: &mut BTreeSet<String>) {
        let feed = &app.feed;
        let Some(coin) = feed.latest.get(&feed.focus) else {
            return;
        };
        visible.insert(coin.mint.clone());
        self.avatar(feed, coin, 18., 80.);
        self.label(&coin.symbol, 76., 73., 148., 19., WHITE, true, 0);
        let start: String = coin.mint.chars().take(5).collect();
        let end: String = coin
            .mint
            .chars()
            .skip(coin.mint.chars().count().saturating_sub(4))
            .collect();
        self.label(
            format!("{start}…{end}"),
            76.,
            105.,
            143.,
            14.,
            MUTED,
            false,
            0,
        );
        self.label(
            format!("${}", short_num(coin.cap)),
            217.,
            78.,
            126.,
            18.,
            WHITE,
            true,
            2,
        );
        self.label("MKT CAP", 218., 107., 125., 12., MUTED, true, 2);
        let digits = if coin.price < 0.001 { 9 } else { 6 };
        self.label(
            format!("${:.digits$}", coin.price),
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
        for y in (210..396).step_by(19) {
            for x in (20..345).step_by(16) {
                self.fill(x as f32, y as f32, 2., 2., 1., 0x292b2e);
            }
        }

        let history = feed.history.get(&coin.mint);
        let quotes = history.map_or(0, |history| history.len());
        if let Some(history) = history.filter(|_| quotes > 1) {
            let low = history.iter().copied().fold(f64::INFINITY, f64::min);
            let high = history.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let rgb = if history[quotes - 1] >= history[0] {
                MINT
            } else {
                RED
            };
            let py = |value| {
                if high == low {
                    301.
                } else {
                    (382. - 157. * (value - low) / (high - low)) as f32
                }
            };
            let dx = 312. / (quotes - 1) as f32;
            let mut pen = null_mut();
            unsafe {
                GdipCreatePen1(color(rgb), 3., UnitWorld, &mut pen);
                for i in 1..quotes {
                    GdipDrawLine(
                        self.graphics,
                        pen,
                        20. + (i - 1) as f32 * dx,
                        py(history[i - 1]),
                        20. + i as f32 * dx,
                        py(history[i]),
                    );
                }
                GdipDeletePen(pen);
            }
            self.fill(327., py(history[quotes - 1]) - 5., 10., 10., 5., WHITE);
        } else {
            self.label(
                "Collecting live prices",
                18.,
                282.,
                324.,
                16.,
                MUTED,
                false,
                1,
            );
        }
        self.label(
            format!("Session   ·   {quotes} quotes"),
            16.,
            399.,
            174.,
            13.,
            MUTED,
            false,
            0,
        );
        self.label(
            format!("Liq  ${}", short_num(coin.liquidity)),
            187.,
            399.,
            155.,
            13.,
            MUTED,
            false,
            2,
        );
        let held = app
            .wallet
            .positions
            .get(&coin.mint)
            .map_or(0., |position| position.units);
        self.label(
            format!("{:.4} SOL", app.wallet.sol),
            16.,
            433.,
            156.,
            16.,
            WHITE,
            true,
            0,
        );
        self.label(
            format!("{} {}", short_num(held), coin.symbol),
            172.,
            433.,
            171.,
            16.,
            WHITE,
            true,
            2,
        );
        for (i, (side, accent)) in [("Buy", MINT), ("Sell", RED)].into_iter().enumerate() {
            let x = 13. + i as f32 * 169.;
            let selected = app.buy == (i == 0);
            if selected {
                self.ring(x, 491., 165., 83., 20., BLACK, accent);
            }
            self.fill(
                x + 6.,
                497.,
                153.,
                71.,
                15.,
                if selected { accent } else { PANEL },
            );
            self.label(
                side,
                x + 6.,
                500.,
                153.,
                21.,
                if selected { BLACK } else { WHITE },
                true,
                1,
            );
            let amount = if i == 0 {
                format!("{:.2} SOL", app.amount())
            } else {
                format!("{}%", App::PERCENTS[app.ask])
            };
            self.label(
                amount,
                x + 6.,
                534.,
                153.,
                16.,
                if selected { BLACK } else { MUTED },
                true,
                1,
            );
        }
    }

    fn status(&self, app: &App, time: u64) {
        let feed = &app.feed;
        let info = if app.locked {
            "Storage locked · settings in RAM"
        } else if feed.order.is_some() || feed.result.is_some() {
            "Order pending…"
        } else if time < app.until {
            &app.notice
        } else if app.unsaved {
            "Settings in memory only"
        } else if app.detail && feed.quote_failed {
            "Price unavailable · retrying"
        } else if feed.rate_failed {
            "SOL/USD offline · trades paused"
        } else if !app.detail && app.tab == 2 {
            match app.profile_row {
                0 => "Enter  ·  Switch section",
                3 => "Enter  ·  Exchange",
                _ => "Enter  ·  Change value",
            }
        } else if app.detail {
            "↑ ↓  Size      ← →  Side      Enter  Trade"
        } else if feed.list_failed {
            "Market unavailable · retrying"
        } else if feed.list_at == 0 {
            "Updating quotes…"
        } else if app.tab != 0 {
            "Open a position to sell"
        } else {
            ""
        };
        let alert = feed.rate_failed || feed.quote_failed || app.locked || app.unsaved;
        self.label(
            info,
            7.,
            599.,
            346.,
            14.,
            if alert { RED } else { MUTED },
            true,
            1,
        );
    }

    fn draw(&self, app: &mut App) {
        let time = now();
        let mut visible = BTreeSet::new();
        self.image(crate::icon::pixels(), 64, 18., 19., 30., 0.);
        self.label("Pump Dump", 55., 16., 171., 20., WHITE, true, 0);
        self.label("PAPER", 246., 20., 100., 14., MINT, true, 2);
        self.fill(18., 60., 324., 1., 0., 0x28282c);
        if app.detail {
            self.detail(app, time, &mut visible);
        } else if app.tab == 2 {
            self.profile(app);
        } else {
            self.list(app, time, &mut visible);
        }
        app.feed.request_icons(visible);
        self.status(app, time);
        self.nav(app.tab);
    }
}

pub fn draw(app: &mut App) -> Vec<u8> {
    let mut pixels = vec![0; (WIDTH * HEIGHT * 4) as usize];
    let mut bitmap = null_mut();
    unsafe {
        // GDI+ borrows the pixel buffer until the bitmap is disposed.
        if GdipCreateBitmapFromScan0(
            WIDTH,
            HEIGHT,
            WIDTH * 4,
            PARGB32,
            pixels.as_mut_ptr(),
            &mut bitmap,
        ) == Ok
        {
            {
                let view = View::new(bitmap);
                view.draw(app);
            }
            GdipDisposeImage(bitmap.cast());
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn render_preview() {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        assert_eq!(
            unsafe { GdiplusStartup(&mut token, &input, null_mut()) },
            Ok
        );

        let mut app = App::default();
        app.visible(true);
        app.wallet.usd = 750.;
        app.wallet.sol = 2.5;
        let time = now();
        app.feed.rate = 100.;
        app.feed.rate_at = time;
        app.feed.list_at = time;
        let coins = [
            ("Mint Club", "MINT", 0x85e6b9),
            ("Night Ferry", "NITE", 0x8097ef),
            ("Mango", "MNGO", 0xffb661),
            ("Echo Park", "ECHO", 0xebb6ee),
            ("Disco Shrimp", "SHRMP", 0xff9088),
        ];
        for (i, (name, symbol, tint)) in coins.into_iter().enumerate() {
            let coin = Coin {
                mint: format!("SYN{i}t111111111111111111111111pump"),
                name: name.into(),
                symbol: symbol.into(),
                cap: 134_000. - i as f64 * 8_000.,
                price: 0.000134,
                change: if i % 2 == 0 { 12.4 } else { -32.7 },
                liquidity: 50_000.,
            };
            let mut avatar = Vec::with_capacity(48 * 48 * 4);
            let tint = (tint as u32).to_le_bytes();
            for y in 0i32..48 {
                for x in 0i32..48 {
                    let light = (x - 24).pow(2) + (y - 24).pow(2) < 14 * 14;
                    let level = if light { 78 + (x + y) % 18 } else { 22 + y / 2 };
                    avatar.extend(
                        tint[..3]
                            .iter()
                            .map(|channel| (i32::from(*channel) * level / 100) as u8),
                    );
                    avatar.push(255);
                }
            }
            app.feed.icons.insert(coin.mint.clone(), avatar);
            app.feed.rows.push(coin.clone());
            app.feed.record(coin, time);
        }

        let mut preview = RgbaImage::new(3 * WIDTH as u32, HEIGHT as u32);
        let mut capture = |index: u32, app: &mut App| {
            let pixels = draw(app);
            assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
            assert_eq!(&pixels[..4], &[0x0b, 0x0a, 0x09, 0xff]);
            assert!(pixels
                .chunks_exact(4)
                .any(|pixel| pixel == [0xaf, 0xef, 0x87, 0xff]));
            for (i, pixel) in pixels.chunks_exact(4).enumerate() {
                let x = i as u32 % WIDTH as u32;
                let y = i as u32 / WIDTH as u32;
                preview.put_pixel(
                    index * WIDTH as u32 + x,
                    y,
                    Rgba([pixel[2], pixel[1], pixel[0], pixel[3]]),
                );
            }
        };
        capture(0, &mut app);
        assert!(app.feed.wanted.len() == 5);

        let mut coin = app.feed.rows[0].clone();
        app.feed.focus = coin.mint.clone();
        app.detail = true;
        for multiplier in [
            1.1, 0.9, 0.95, 1.3, 1.2, 1.3, 1.1, 1.5, 2.1, 2.5, 2., 4., 5., 3., 1.7, 1.3, 1.4,
        ] {
            coin.price = 0.000134 * multiplier;
            app.feed.record(coin.clone(), time);
        }
        capture(1, &mut app);
        assert_eq!(app.feed.wanted, [coin.mint].into());

        app.detail = false;
        app.tab = 2;
        app.profile_row = 3;
        capture(2, &mut app);
        assert!(app.feed.wanted.is_empty());
        unsafe { GdiplusShutdown(token) };

        std::fs::create_dir_all("build").unwrap();
        preview.save("build/preview.png").unwrap();
        image::save_buffer(
            "build/icon.png",
            &crate::icon::rgba(),
            64,
            64,
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}
