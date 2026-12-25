use super::{cycle, App};
use crate::now;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_LEFT, VK_PRIOR, VK_R, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

impl App {
    fn set_preset(&mut self, delta: isize) {
        let (index, count) = match (self.percent(), self.buy) {
            (false, true) => (&mut self.bid, Self::SIZES.len()),
            (false, false) => (&mut self.sell_sol, Self::SIZES.len()),
            (true, true) => (&mut self.buy_percent, Self::PERCENTS.len()),
            (true, false) => (&mut self.ask, Self::PERCENTS.len()),
        };
        *index = cycle(*index, delta, count);
        self.persist_presets();
    }

    pub fn key(&mut self, key: u16) {
        if self.editor.is_some() {
            self.edit_key(key);
            return;
        }
        if (self.detail && self.mode_focus && key == VK_RETURN)
            || (key == VK_SPACE && (self.detail || (self.tab == 2 && self.presets)))
        {
            self.percent_mode = Some(!self.percent());
            self.persist_presets();
            return;
        }
        if self.tab == 3 && key == VK_SPACE {
            if self.exact.take().is_none() {
                self.edit_amount()
            } else {
                self.profile_row = 1;
                self.until = 0;
            }
            return;
        }
        if key == VK_SPACE && self.tab == 0 && !self.detail && self.feed.section == 0 {
            self.feed.sort = cycle(self.feed.sort, 1, 4);
            self.index = 0;
            self.until = 0;
            return;
        }
        if matches!(key, VK_TAB | VK_PRIOR) {
            if self.tab == 0 && !self.detail {
                self.feed.section = cycle(self.feed.section, if key == VK_TAB { 1 } else { -1 }, 3);
                self.index = 0;
                self.until = 0;
            }
            return;
        }
        if key == VK_R {
            if self.detail {
                self.detail = false;
                self.feed.focus.clear();
                self.feed.quote_failed = false;
            } else {
                self.visible(false);
            }
            return;
        }

        let x = isize::from(key == VK_RIGHT) - isize::from(key == VK_LEFT);
        let y = isize::from(key == VK_DOWN) - isize::from(key == VK_UP);
        if !self.detail && x != 0 {
            self.tab = cycle(self.tab, x, 4);
            self.index = 0;
            self.profile_row = 0;
            self.until = 0;
            return;
        }

        if self.detail {
            if x != 0 {
                let current = if self.mode_focus {
                    0
                } else if self.buy {
                    1
                } else {
                    2
                };
                let next = cycle(current, x, 3);
                self.mode_focus = next == 0;
                self.buy = next == 1;
            }
            if y != 0 && !self.mode_focus {
                self.set_preset(y);
            }
            if key == VK_RETURN {
                self.queue_order();
            }
        } else if self.tab < 2 {
            let rows = self.items();
            self.index = self
                .index
                .saturating_add_signed(y)
                .min(rows.len().saturating_sub(1));
            if let Some(coin) = rows.get(self.index).filter(|_| key == VK_RETURN) {
                self.feed.focus.clone_from(&coin.mint);
                self.feed.quote_failed = false;
                self.detail = true;
                self.mode_focus = false;
                self.buy = self.tab == 0;
                self.until = 0;
                self.feed
                    .latest
                    .entry(coin.mint.clone())
                    .or_insert_with(|| coin.clone());
            }
        } else {
            let count = if self.tab == 2 && !self.presets {
                self.wallet.history.len() + 1
            } else {
                3
            };
            self.profile_row = cycle(self.profile_row, y, count);
            if key == VK_RETURN {
                self.select_profile();
            }
        }
    }

    fn select_profile(&mut self) {
        if self.tab == 2 {
            if self.profile_row == 0 {
                self.presets = !self.presets;
            } else if self.presets {
                self.buy = self.profile_row == 1;
                self.set_preset(1);
            }
            return;
        }
        if self.profile_row < 2 {
            self.until = 0;
            self.receipt = None;
        }
        if self.profile_row == 0 {
            self.deposit = !self.deposit;
        } else if self.profile_row == 1 {
            if self.exact.is_some() {
                self.edit_amount()
            } else {
                self.size = cycle(self.size, 1, Self::PERCENTS.len());
            }
        } else if self.available() {
            if !self.fresh() {
                diag!("wallet.refused reason=rate buy_sol={}", self.deposit);
                self.say("SOL/USD unavailable");
                return;
            }
            let Some((usd, sol)) = self.exchange_quote() else {
                diag!(
                    "wallet.refused reason=quote bank_read={} buy_sol={}",
                    self.bank.is_some(),
                    self.deposit
                );
                self.say(if self.bank.is_none() {
                    "BuckMe unavailable"
                } else {
                    let full =
                        !self.deposit && self.bank >= Some(crate::platform::vise::story::MAX_BANK);
                    if self.exact.is_some() || full {
                        "Check balance or bank limit"
                    } else {
                        "Minimum transfer $1"
                    }
                });
                return;
            };
            let bank = self.bank.unwrap();
            let delta = if self.deposit { -usd } else { usd };
            let mut next = self.wallet.clone();
            next.sol += if self.deposit { sol } else { -sol };
            self.receipt = None;
            if !self.publish(next, Some((bank, delta))) {
                diag!(
                    "wallet.refused reason=transfer buy_sol={} locked={}",
                    self.deposit,
                    self.locked
                );
            } else {
                self.bank = Some(bank + delta);
                if self.deposit {
                    self.say("SOL received")
                } else {
                    self.receipt = Some((usd, now() + 5500));
                    self.say("BuckMe transfer complete")
                }
            }
        } else {
            diag!(
                "wallet.refused reason={} buy_sol={}",
                if self.locked { "locked" } else { "pending" },
                self.deposit
            );
        }
    }
}
