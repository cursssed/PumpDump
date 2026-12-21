use std::collections::BTreeSet;
use std::ptr::null_mut;

use windows_sys::core::w;
use windows_sys::Win32::Graphics::GdiPlus::*;

use crate::market::{spot, stock};
use crate::{model::App, now, Coin, Feed};

pub const WIDTH: i32 = 360;
pub const HEIGHT: i32 = 720;
pub const PARGB32: i32 = 0x000e200b;

const BLACK: u32 = 0x090a0b;
const WHITE: u32 = 0xf5f6f7;
const MUTED: u32 = 0xa7a8b1;
const MINT: u32 = 0x87efaf;
const RED: u32 = 0xff6480;
const META_SIZE: f32 = 15.;
const SCREEN_TITLE: f32 = 24.;
const PANEL: u32 = 0x181a1d;

fn unit_price(value: f64) -> String {
    let mut text = format!("${value:.prec$}", prec = if value < 1. { 5 } else { 2 });
    if let Some(mut end) = text.find('.') {
        while end > 4 {
            end -= 3;
            text.insert(end, ',');
        }
    }
    text
}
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

fn tone(value: f64) -> u32 {
    if value < 0. {
        RED
    } else {
        MINT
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

    fn crypto_mark(&self, symbol: &str, x: f32, y: f32) {
        let bg = match symbol {
            "BTC" => 0xf7931a,
            "ETH" => 0xedf0fa,
            "SOL" => 0x030304,
            "XRP" => 0x202126,
            "ADA" => 0x1849ba,
            "AVAX" => 0xe84142,
            "DOT" => 0xeb167c,
            "LTC" => 0x3461ab,
            _ => 0x315dee,
        };
        self.fill(x, y, 48., 48., 13., bg);
        let polygon = |rgb, points: &[(f32, f32)]| {
            let p: Vec<PointF> = points
                .iter()
                .map(|(a, b)| PointF { X: x + a, Y: y + b })
                .collect();
            unsafe {
                let mut brush = null_mut();
                GdipCreateSolidFill(color(rgb), &mut brush);
                GdipFillPolygon(
                    self.graphics,
                    brush.cast(),
                    p.as_ptr(),
                    p.len() as i32,
                    FillModeWinding,
                );
                GdipDeleteBrush(brush.cast());
            }
        };
        match symbol {
            "BTC" => {
                let mut state = 0;
                unsafe {
                    GdipSaveGraphics(self.graphics, &mut state);
                    GdipTranslateWorldTransform(
                        self.graphics,
                        x + 24.,
                        y + 24.,
                        MatrixOrderPrepend,
                    );
                    GdipRotateWorldTransform(self.graphics, 14., MatrixOrderPrepend);
                }
                for dx in [-5., 1.] {
                    self.fill(dx, -16., 2.2, 32., 0., WHITE);
                }
                self.label("B", -19., -26., 38., 30., WHITE, true, 1);
                unsafe {
                    GdipRestoreGraphics(self.graphics, state);
                }
            }
            "ETH" => {
                polygon(0x747986, &[(24., 5.), (13., 24.), (24., 30.)]);
                polygon(0x292d37, &[(24., 5.), (35., 24.), (24., 30.)]);
                polygon(0x4b5060, &[(24., 19.), (13., 24.), (24., 30.)]);
                polygon(0x131723, &[(24., 19.), (35., 24.), (24., 30.)]);
                polygon(0x747986, &[(13., 27.), (24., 33.), (24., 43.)]);
                polygon(0x242633, &[(35., 27.), (24., 33.), (24., 43.)]);
            }
            "SOL" => {
                for (i, c) in [0x33ebaf, 0x55ace8, 0xa573ff].into_iter().enumerate() {
                    let top = 12. + i as f32 * 9.;
                    let d = if i == 1 { 5. } else { 0. };
                    polygon(
                        c,
                        &[
                            (14. - d, top),
                            (39. - d, top),
                            (34. + d, top + 6.),
                            (9. + d, top + 6.),
                        ],
                    );
                }
            }
            "ADA" | "DOT" | "LINK" => {
                for i in 0..6 {
                    let a = i as f32 * std::f32::consts::TAU / 6.;
                    let (dx, dy) = a.sin_cos();
                    if symbol == "LINK" {
                        if i == 0 {
                            for (r, c) in [(16., WHITE), (10., bg)] {
                                let pts: Vec<_> = (0..6)
                                    .map(|j| {
                                        let a = j as f32 * std::f32::consts::TAU / 6.;
                                        (24. + r * a.sin(), 24. + r * a.cos())
                                    })
                                    .collect();
                                polygon(c, &pts);
                            }
                        }
                    } else if symbol == "DOT" {
                        self.fill(x + 21. + dx * 13., y + 21. + dy * 13., 6., 6., 3., WHITE);
                    } else {
                        for (r, size) in [(6., 4.5), (12., 3.), (17., 1.8)] {
                            self.fill(
                                x + 24. + r * dx - size / 2.,
                                y + 24. + r * dy - size / 2.,
                                size,
                                size,
                                size / 2.,
                                WHITE,
                            );
                        }
                        self.fill(
                            x + 22.7 + 14. * a.cos(),
                            y + 22.7 + 14. * a.sin(),
                            2.6,
                            2.6,
                            1.3,
                            WHITE,
                        );
                    }
                }
            }
            "AVAX" => {
                polygon(WHITE, &[(24., 8.), (8., 36.), (20., 36.), (30., 19.)]);
                polygon(WHITE, &[(32., 24.), (25., 36.), (39., 36.)]);
            }
            "XRP" => {
                for dy in [-1., 1.] {
                    polygon(
                        WHITE,
                        &[
                            (8., 24. + dy * 12.),
                            (14., 24. + dy * 12.),
                            (24., 24. + dy * 3.),
                            (34., 24. + dy * 12.),
                            (40., 24. + dy * 12.),
                            (28., 24. + dy * 1.),
                            (20., 24. + dy * 1.),
                        ],
                    );
                }
            }
            _ => self.label("Ł", x, y - 2., 48., 31., WHITE, true, 1),
        }
    }
    fn avatar(&self, feed: &Feed, coin: &Coin, x: f32, y: f32) {
        if spot(&coin.mint) {
            self.crypto_mark(&coin.symbol, x, y);
            return;
        }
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

    fn loading(&self, feed: &Feed, time: u64) {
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

    fn profile(&self, app: &App) {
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
        if app.presets {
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
            return;
        }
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

    fn setting(&self, y: f32, title: &str, value: String, selected: bool) {
        if selected {
            self.ring(15., y, 330., 56., 16., 0x101c19, MINT);
        } else {
            self.fill(15., y, 330., 56., 16., PANEL);
        }
        self.label(title, 30., y + 14., 134., 16., WHITE, true, 0);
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

    fn wallet(&self, app: &App) {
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
        if let Some(e) = &app.editor {
            self.fill(15., 329., 330., 247., 22., PANEL);
            self.label(
                if app.deposit {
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
            return;
        }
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
                format!("Get {sol:.5} SOL"),
            ),
            Some((usd, sol)) => (format!("Pay {sol:.5} SOL"), format!("Get ${usd} in BuckMe")),
            None => (
                "".into(),
                if app.bank.is_none() {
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
        if app.profile_row == 2 {
            self.ring(12., 502., 336., 65., 21., BLACK, MINT);
        }
        self.fill(
            18.,
            508.,
            324.,
            53.,
            16.,
            if quote.is_some() { MINT } else { PANEL },
        );
        self.label(
            receive,
            18.,
            518.,
            324.,
            19.,
            if quote.is_some() { BLACK } else { MUTED },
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

    fn list(&self, app: &mut App, time: u64, visible: &mut BTreeSet<String>) {
        let portfolio = app.tab != 0;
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
        let priced = !portfolio && app.feed.section != 0;
        let rows = app.items();
        app.index = app.index.min(rows.len().saturating_sub(1));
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

    fn detail(&self, app: &App, time: u64, visible: &mut BTreeSet<String>) {
        let feed = &app.feed;
        let Some(coin) = feed.latest.get(&feed.focus) else {
            return;
        };
        if !spot(&coin.mint) {
            visible.insert(coin.mint.clone());
        }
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
        for y in (202..351).step_by(19) {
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
                    269.
                } else {
                    (342. - 133. * (value - low) / (high - low)) as f32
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
                254.,
                324.,
                16.,
                MUTED,
                false,
                1,
            );
        }
        self.label(
            if feed.dead.contains(&coin.mint) {
                "No liquidity".to_owned()
            } else if feed.historical.contains(&coin.mint) {
                format!("5m  ·  {} bars", quotes.saturating_sub(1))
            } else {
                format!("Live  ·  {quotes} quotes")
            },
            16.,
            357.,
            174.,
            META_SIZE,
            MUTED,
            false,
            0,
        );
        self.label(
            if spot(&coin.mint) {
                format!("Vol  ${}", short_num(coin.liquidity * 100.))
            } else {
                format!("Liq  ${}", short_num(coin.liquidity))
            },
            187.,
            357.,
            155.,
            META_SIZE,
            MUTED,
            false,
            2,
        );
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

        if feed.dead.contains(&coin.mint) {
            self.fill(14., 497., 332., 71., 15., PANEL);
            self.label("Trading paused", 14., 505., 332., 18., WHITE, true, 1);
            self.label("No liquidity", 14., 535., 332., 15., RED, true, 1);
            return;
        }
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
        let info = if app.editor.is_some() {
            "Select   Apply     ·     Back   Cancel"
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
            if app.exact.is_some() {
                "Space / Y   Percent   ·   Select   Confirm"
            } else {
                "Space / Y   Exact $   ·   Select   Confirm"
            }
        } else if app.detail {
            "↑ ↓  Size      ← →  Side      Select  Trade"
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
            598.,
            346.,
            15.,
            if alert { RED } else { MUTED },
            false,
            1,
        );
    }

    fn draw(&self, app: &mut App) {
        let time = now();
        let mut visible = BTreeSet::new();
        self.image(crate::icon::pixels(), 64, 16., 14., 32., 0.);
        self.label("Pump & Dump", 52., 15., 151., 17., WHITE, true, 0);
        if app.detail || app.tab == 0 {
            self.fill(215., 14., 130., 33., 16., 0x16271f);
            self.label(
                format!("{:.4} SOL", app.wallet.sol),
                215.,
                17.,
                130.,
                16.,
                MINT,
                true,
                1,
            );
        } else {
            self.label("STORY", 246., 20., 100., 14., MINT, true, 2);
        }
        self.fill(0., 59., 360., 1., 0., 0x202124);
        if app.detail {
            self.detail(app, time, &mut visible);
        } else if app.tab == 2 {
            self.profile(app);
        } else if app.tab == 3 {
            self.wallet(app);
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
    #[ignore = "queries live market lists, quotes and visible logos"]
    fn live_sections() {
        use crate::market::Market;
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let mut app = App::default();
                app.visible(true);
                let market = Market::new();
                let mut preview = RgbaImage::new(3 * WIDTH as u32, HEIGHT as u32);
                for section in 0..3 {
                    let rows = market.section(section).await;
                    println!("section {section}: {} assets", rows.len());
                    assert!(!rows.is_empty());
                    if section > 0 {
                        let focused = market.quote(&rows[0].mint).await.expect("focused quote");
                        assert_eq!(focused.mint, rows[0].mint);
                        assert!(focused.price > 0. && focused.liquidity > 0.);
                        println!("focus {} {}", focused.symbol, focused.price);
                        let mut ledger = crate::model::Ledger::default();
                        ledger.sol = 1.;
                        assert!(ledger.trade(
                            true,
                            &focused.mint,
                            &focused.symbol,
                            0.1,
                            focused.price,
                            focused.liquidity,
                            100.
                        ));
                        assert!(ledger.trade(
                            false,
                            &focused.mint,
                            &focused.symbol,
                            1.,
                            focused.price,
                            focused.liquidity,
                            100.
                        ));
                        assert!(ledger.realized_sol < 0.);
                    }
                    app.feed.section = section;
                    app.feed.icons.clear();
                    for row in rows.iter().take(5).filter(|r| !spot(&r.mint)) {
                        app.feed
                            .icons
                            .insert(row.mint.clone(), market.icon(&row.mint).await);
                    }
                    let time = now();
                    for row in &rows {
                        app.feed.record(row.clone(), time);
                    }
                    app.feed.lists[section].rows = rows;
                    app.feed.lists[section].list_at = time;
                    let input = GdiplusStartupInput {
                        GdiplusVersion: 1,
                        ..Default::default()
                    };
                    let mut token = 0;
                    assert_eq!(
                        unsafe { GdiplusStartup(&mut token, &input, null_mut()) },
                        Ok
                    );
                    let pixels = draw(&mut app);
                    unsafe { GdiplusShutdown(token) };
                    for (i, p) in pixels.chunks_exact(4).enumerate() {
                        preview.put_pixel(
                            section as u32 * WIDTH as u32 + i as u32 % WIDTH as u32,
                            i as u32 / WIDTH as u32,
                            Rgba([p[2], p[1], p[0], p[3]]),
                        );
                    }
                }
                preview.save("build/markets.png").unwrap();
            });
    }

    #[test]
    fn price_formatting() {
        assert_eq!(unit_price(999.999), "$1,000.00");
        assert_eq!(unit_price(106501.2), "$106,501.20");
        assert_eq!(unit_price(0.00231), "$0.00231");
    }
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
        app.bank = Some(750);
        app.wallet.sol = 2.5;
        let time = now();
        app.feed.rate = 100.;
        app.feed.rate_at = time;
        app.feed.lists[0].list_at = time;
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
            app.feed.lists[0].rows.push(coin.clone());
            app.feed.record(coin, time);
        }

        let mut preview = RgbaImage::new(4 * WIDTH as u32, HEIGHT as u32);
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
        // Every crypto mark must stay inside its tile, away from the header.
        let fixture_icons = app.feed.icons.clone();
        let baseline = draw(&mut app);
        for &(pair, _, symbol, name) in crate::market::CRYPTO {
            app.feed.section = 1;
            app.feed.lists[1].rows = vec![Coin {
                mint: format!("kraken:{pair}"),
                symbol: symbol.into(),
                name: name.into(),
                price: 1.,
                ..Default::default()
            }];
            let image = draw(&mut app);
            assert!(
                image[..360 * 55 * 4] == baseline[..360 * 55 * 4],
                "header changed: {symbol}"
            );
        }
        app.feed.section = 0;
        app.feed.icons = fixture_icons;
        capture(0, &mut app);
        assert!(app.feed.wanted.len() == 5);

        let mut coin = app.feed.lists[0].rows[0].clone();
        app.feed.focus = coin.mint.clone();
        app.detail = true;
        for multiplier in [
            1.1, 0.9, 0.95, 1.3, 1.2, 1.3, 1.1, 1.5, 2.1, 2.5, 2., 4., 5., 3., 1.7, 1.3, 1.4,
        ] {
            coin.price = 0.000134 * multiplier;
            app.feed.record(coin.clone(), time);
        }
        for (buy, price) in [
            (true, 0.000134),
            (false, 0.00009),
            (true, 0.00011),
            (false, 0.00017),
        ] {
            assert!(app
                .wallet
                .trade(buy, &coin.mint, &coin.symbol, 0.25, price, 50000., 100.));
        }
        capture(1, &mut app);
        assert_eq!(app.feed.wanted, [coin.mint].into());

        app.detail = false;
        app.tab = 2;
        app.profile_row = 1;
        capture(2, &mut app);
        app.tab = 3;
        app.profile_row = 2;
        app.feed.rates = [98., 98.3, 98.1, 98.9, 99., 99.5, 99.2, 99.6, 100.].into();
        capture(3, &mut app);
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
