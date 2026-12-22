use crate::providers::spot;
use crate::ui::{theme::*, View};
use crate::Coin;
use crate::Feed;
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;

impl View {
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
    pub(in crate::ui) fn avatar(&self, feed: &Feed, coin: &Coin, x: f32, y: f32) {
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
}
