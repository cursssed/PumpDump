pub(super) const BLACK: u32 = 0x090a0b;
pub(super) const WHITE: u32 = 0xf5f6f7;
pub(super) const MUTED: u32 = 0xa7a8b1;
pub(super) const MINT: u32 = 0x87efaf;
pub(super) const RED: u32 = 0xff6480;
pub(super) const META_SIZE: f32 = 15.;
pub(super) const SCREEN_TITLE: f32 = 24.;
pub(super) const PANEL: u32 = 0x181a1d;

pub(super) fn unit_price(value: f64) -> String {
    let mut text = format!("${value:.prec$}", prec = if value < 1. { 5 } else { 2 });
    if let Some(mut end) = text.find('.') {
        while end > 4 {
            end -= 3;
            text.insert(end, ',');
        }
    }
    text
}
pub(super) fn short_num(value: f64) -> String {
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

pub(super) fn tone(value: f64) -> u32 {
    if value < 0. {
        RED
    } else {
        MINT
    }
}
pub(super) fn color(rgb: u32) -> u32 {
    0xff000000 | rgb
}
