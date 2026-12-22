mod avatars;
mod canvas;
mod chrome;
mod price_chart;
mod screens;
#[cfg(test)]
mod tests;
mod theme;
use crate::{app::App, now};
use canvas::View;
use std::collections::BTreeSet;
use std::ptr::null_mut;
use theme::*;
use windows_sys::Win32::Graphics::GdiPlus::*;
pub const WIDTH: i32 = 360;
pub const HEIGHT: i32 = 720;
pub const PARGB32: i32 = 0x000e200b;

impl View {
    fn draw(&self, app: &mut App) {
        let time = now();
        let mut visible = BTreeSet::new();
        self.image(crate::platform::vise::icon::pixels(), 64, 16., 14., 32., 0.);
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
