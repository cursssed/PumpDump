mod detail;
mod list;
mod profile;
mod wallet;
use super::{theme::*, View};
impl View {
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
}
