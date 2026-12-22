use crate::{app::App, ui};
use image::{imageops, RgbaImage};

#[derive(Default)]
pub(super) struct Album {
    frames: Vec<RgbaImage>,
}
impl Album {
    pub(super) fn shot(&mut self, a: &mut App, title: &str) {
        let icons = a.feed.icons.clone();
        let mut px = ui::draw(a);
        a.feed.icons = icons;
        for c in px.chunks_exact_mut(4) {
            c.swap(0, 2)
        }
        let frame = RgbaImage::from_raw(360, 720, px).unwrap();
        frame
            .save(format!(
                "build/screens/{:02}-{title}.png",
                self.frames.len() + 1
            ))
            .unwrap();
        self.frames.push(frame);
    }
    pub(super) fn finish(self) {
        let mut sheet = RgbaImage::from_pixel(
            4 * 372 + 12,
            732 * (self.frames.len() as u32).div_ceil(4) + 12,
            image::Rgba([38, 40, 44, 255]),
        );
        for (i, frame) in self.frames.iter().enumerate() {
            let i = i as i64;
            imageops::replace(&mut sheet, frame, 12 + i % 4 * 372, 12 + i / 4 * 732);
        }
        sheet.save("build/screens.png").unwrap();
        println!("Rendered {} screens", self.frames.len());
    }
}
