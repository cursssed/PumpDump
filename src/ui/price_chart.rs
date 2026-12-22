use super::{theme::*, View};
use crate::{providers::spot, Coin, Feed};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::GdiPlus::*;
impl View {
    pub(super) fn price_chart(&self, feed: &Feed, coin: &Coin) {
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
    }
}
