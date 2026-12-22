use super::{cycle, AmountEdit, App};
use crate::domain::{can_credit, positive};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_LEFT, VK_R, VK_RETURN, VK_RIGHT, VK_UP,
};

impl App {
    pub fn exchange_quote(&self) -> Option<(i64, f64)> {
        if !self.fresh() || !self.available() {
            return None;
        }
        let bank = self.bank?;
        let source = if self.deposit {
            bank as f64
        } else {
            self.wallet.sol * self.feed.rate
        };
        let dollars = self
            .exact
            .map_or_else(|| (source * self.fraction()).floor(), |n| n as f64);
        if dollars > source
            || (!self.deposit && dollars > (crate::platform::vise::story::MAX_BANK - bank) as f64)
        {
            return None;
        }
        if !(1.0..=crate::platform::vise::story::MAX_BANK as f64).contains(&dollars) {
            return None;
        }
        let sol = dollars / self.feed.rate;
        if !positive(sol)
            || (self.deposit && !can_credit(self.wallet.sol, sol))
            || (!self.deposit
                && (sol > self.wallet.sol || self.wallet.sol - sol >= self.wallet.sol))
        {
            return None;
        }
        Some((dollars as i64, sol))
    }

    pub(super) fn edit_amount(&mut self) {
        self.editor = Some(AmountEdit {
            value: self.exact.unwrap_or(0),
            place: 0,
            typing: false,
        });
        self.until = 0;
        self.receipt = None;
        self.profile_row = 1;
    }
    pub(super) fn edit_key(&mut self, key: u16) {
        let Some(e) = self.editor.as_mut() else {
            return;
        };
        match key {
            VK_R => self.editor = None,
            VK_RETURN => {
                if e.value == 0 {
                    return;
                }
                self.exact = Some(e.value);
                self.editor = None;
                self.profile_row = 2;
            }
            VK_LEFT | VK_RIGHT => {
                e.place = cycle(e.place, if key == VK_LEFT { 1 } else { -1 }, 9);
                e.typing = false;
            }
            VK_UP | VK_DOWN => {
                let unit = 10_i64.pow(e.place as u32);
                let old = (e.value / unit) % 10;
                let digit = (old + if key == VK_UP { 1 } else { 9 }) % 10;
                e.value += (digit - old) * unit;
                e.typing = false;
            }
            48..=57 => {
                if !e.typing {
                    e.value = 0;
                }
                if e.value < 100_000_000 {
                    e.value = e.value * 10 + i64::from(key - 48)
                }
                e.place = 0;
                e.typing = true;
            }
            8 => {
                e.value /= 10;
                e.place = 0;
                e.typing = true;
            }
            _ => {}
        }
    }
}
