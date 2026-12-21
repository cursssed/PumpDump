use crate::{now, Coin, Feed, Order};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    VK_DOWN, VK_LEFT, VK_PRIOR, VK_R, VK_RETURN, VK_RIGHT, VK_SPACE, VK_TAB, VK_UP,
};

#[derive(Clone, Debug, Serialize)]
pub struct Position {
    #[serde(rename = "costSol")]
    pub cost_sol: f64,
    pub symbol: String,
    pub units: f64,
}

const HISTORY_LIMIT: usize = 500;

#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub symbol: String,
    pub mint: String,
    pub buy: bool,
    pub units: f64,
    pub sol: f64,
    pub pnl_sol: f64,
    pub time: u64,
}

impl Trade {
    fn valid(&self) -> bool {
        !self.symbol.is_empty()
            && !self.mint.is_empty()
            && positive(self.units)
            && positive(self.sol)
            && self.pnl_sol.is_finite()
            && self.pnl_sol <= self.sol
            && (!self.buy || self.pnl_sol == 0.0)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Ledger {
    pub history: Vec<Trade>,
    #[serde(rename = "realizedSol")]
    pub realized_sol: f64,
    pub positions: BTreeMap<String, Position>,
    pub sol: f64,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            positions: BTreeMap::new(),
            history: Vec::new(),
            realized_sol: 0.0,
            sol: 0.0,
        }
    }
}

fn positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn valid_fraction(fraction: f64) -> bool {
    positive(fraction) && fraction <= 1.0
}

fn can_credit(balance: f64, amount: f64) -> bool {
    let total = balance + amount;
    positive(amount) && total.is_finite() && total > balance
}

fn read_number(value: &Value) -> Option<f64> {
    let number = value.as_f64()?;
    (number.is_finite() && number >= 0.0).then_some(number)
}

fn pool_output_usd(input_usd: f64, reserve_usd: f64) -> f64 {
    if !positive(input_usd) || !positive(reserve_usd) {
        return 0.0;
    }

    let net_input = input_usd * 0.997;
    // Use the smaller value as the numerator to avoid overflow in the ratio.
    if net_input <= reserve_usd {
        net_input / (1.0 + net_input / reserve_usd)
    } else {
        reserve_usd / (1.0 + reserve_usd / net_input)
    }
}

impl Ledger {
    // Recorded on the candidate ledger, so a failed save discards the fill too.
    fn record_fill(&mut self, trade: Trade) {
        if self.history.len() == HISTORY_LIMIT {
            self.history.remove(0);
        }
        self.realized_sol += trade.pnl_sol;
        self.history.push(trade);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn trade(
        &mut self,
        buy: bool,
        mint: &str,
        symbol: &str,
        fraction: f64,
        price_usd: f64,
        liquidity_usd: f64,
        sol_usd: f64,
    ) -> bool {
        if mint.is_empty()
            || !valid_fraction(fraction)
            || !positive(price_usd)
            || !positive(liquidity_usd)
            || !positive(sol_usd)
        {
            return false;
        }

        let time = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        // Quoted liquidity is the combined value of both sides of the pool.
        let reserve_usd = liquidity_usd / 2.0;
        if buy {
            let spent = self.sol * fraction;
            let received = pool_output_usd(spent * sol_usd, reserve_usd) / price_usd;
            if symbol.is_empty()
                || !positive(spent)
                || !positive(received)
                || self.sol - spent >= self.sol
            {
                return false;
            }

            if let Some(position) = self.positions.get_mut(mint) {
                if !can_credit(position.units, received) || !can_credit(position.cost_sol, spent) {
                    return false;
                }

                position.units += received;
                position.cost_sol += spent;
            } else {
                self.positions.insert(
                    mint.to_owned(),
                    Position {
                        symbol: symbol.to_owned(),
                        units: received,
                        cost_sol: spent,
                    },
                );
            }

            self.sol -= spent;
            self.record_fill(Trade {
                symbol: symbol.to_owned(),
                mint: mint.to_owned(),
                buy,
                units: received,
                sol: spent,
                pnl_sol: 0.0,
                time,
            });
            return true;
        }

        let Some(position) = self.positions.get_mut(mint) else {
            return false;
        };
        let units = position.units * fraction;
        let remaining = position.units - units;
        let received = pool_output_usd(units * price_usd, reserve_usd) / sol_usd;
        if !positive(units) || remaining >= position.units || !can_credit(self.sol, received) {
            return false;
        }

        // Allocate the weighted average entry cost in proportion to units sold.
        let remaining_cost = position.cost_sol * (remaining / position.units);
        let pnl_sol = received - (position.cost_sol - remaining_cost);
        if !(self.realized_sol + pnl_sol).is_finite() {
            return false;
        }
        let symbol = position.symbol.clone();
        if remaining == 0.0 {
            self.positions.remove(mint);
        } else {
            position.cost_sol = remaining_cost;
            position.units = remaining;
        }

        self.sol += received;
        self.record_fill(Trade {
            symbol,
            mint: mint.to_owned(),
            buy,
            units,
            sol: received,
            pnl_sol,
            time,
        });
        true
    }

    pub(crate) fn from_json(data: &Value) -> Option<Self> {
        let sol = read_number(data.get("sol")?)?;
        let holdings = data.get("positions")?.as_object()?;
        let mut positions = BTreeMap::new();
        for (mint, value) in holdings {
            let symbol = value.get("symbol")?.as_str()?;
            let units = read_number(value.get("units")?)?;
            let cost_sol = read_number(value.get("costSol")?)?;
            if mint.is_empty() || symbol.is_empty() || units == 0.0 {
                return None;
            }

            positions.insert(
                mint.clone(),
                Position {
                    symbol: symbol.to_owned(),
                    units,
                    cost_sol,
                },
            );
        }

        let (history, realized_sol) = match (data.get("history"), data.get("realizedSol")) {
            (None, None) => (Vec::new(), 0.0),
            (Some(rows), Some(total)) => {
                let total = total.as_f64()?;
                if !total.is_finite() || rows.as_array()?.len() > HISTORY_LIMIT {
                    return None;
                }
                let trades: Vec<Trade> = serde::Deserialize::deserialize(rows).ok()?;
                if !trades.iter().all(Trade::valid) {
                    return None;
                }
                (trades, total)
            }
            _ => return None,
        };
        Some(Self {
            history,
            realized_sol,

            sol,
            positions,
        })
    }
}

pub struct AmountEdit {
    pub value: i64,
    pub place: usize,
    typing: bool,
}
pub struct App {
    pub feed: Feed,
    pub wallet: Ledger,
    pub file: PathBuf,
    bridge: Option<crate::story::Bridge>,
    generation: u64,
    pub bank: Option<i64>,
    pub receipt: Option<(i64, u64)>,
    pub locked: bool,
    pub detail: bool,
    pub buy: bool,
    pub tab: usize,
    pub index: usize,
    pub size: usize,
    pub exact: Option<i64>,
    pub editor: Option<AmountEdit>,
    pub profile_row: usize,
    pub presets: bool,
    pub deposit: bool,
    pub unsaved: bool,
    pub bid: usize,
    pub ask: usize,
    pub notice: String,
    pub until: u64,
}

impl Default for App {
    fn default() -> Self {
        Self {
            feed: Feed::default(),
            wallet: Ledger::default(),
            file: PathBuf::new(),
            locked: false,
            bridge: None,
            generation: 0,
            bank: None,
            receipt: None,
            detail: false,
            buy: true,
            tab: 0,
            index: 0,
            size: 1,
            exact: None,
            editor: None,
            profile_row: 0,
            presets: false,
            deposit: true,
            unsaved: false,
            bid: 2,
            ask: 3,
            notice: String::new(),
            until: 0,
        }
    }
}

const MAX_WALLET_BYTES: u64 = 4 * 1024 * 1024;

fn settings(file: &Path) -> Option<Value> {
    let mut buffer = Vec::new();
    File::open(file)
        .ok()?
        .take(MAX_WALLET_BYTES + 1)
        .read_to_end(&mut buffer)
        .ok()?;
    if buffer.len() as u64 > MAX_WALLET_BYTES {
        return None;
    }
    let bytes = buffer.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&buffer);
    serde_json::from_slice(bytes).ok()
}

fn read_preset(data: &Value, key: &str, count: usize, default: usize) -> usize {
    data.get(key)
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&value| value < count)
        .unwrap_or(default)
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn failure(stage: &'static str, error: io::Error) -> (&'static str, i32) {
    (stage, error.raw_os_error().unwrap_or_default())
}

fn save_settings(path: &Path, bid: usize, ask: usize) -> Result<(), (&'static str, i32)> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let mut data = serde_json::json!({});
    data["quickBuy"] = Value::from(bid);
    data["quickSell"] = Value::from(ask);
    let bytes = serde_json::to_vec(&data).map_err(|_| ("serialize", 0))?;
    let mut out = File::create(&temp).map_err(|err| failure("open_errno", err))?;
    out.write_all(&bytes)
        .map_err(|err| failure("write_errno", err))?;
    out.flush().map_err(|err| failure("write_errno", err))?;
    drop(out);

    if fs::read(&temp).map_err(|_| ("verify", 0))? != bytes {
        return Err(("verify", 0));
    }
    let from = wide_path(&temp);
    let to = wide_path(path);
    // Both paths remain valid, NUL-terminated UTF-16 strings for the call.
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(failure("replace_win32", io::Error::last_os_error()));
    }
    Ok(())
}

impl App {
    pub const SIZES: [f64; 9] = [0.01, 0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0];
    pub const PERCENTS: [i32; 4] = [10, 25, 50, 100];

    pub fn amount(&self) -> f64 {
        Self::SIZES[self.bid]
    }

    pub fn fraction(&self) -> f64 {
        Self::PERCENTS[self.size] as f64 / 100.0
    }

    pub fn fresh(&self) -> bool {
        self.feed.active
            && !self.feed.rate_failed
            && positive(self.feed.rate)
            && now().wrapping_sub(self.feed.rate_at) < 150_000
    }

    pub fn say(&mut self, message: impl Into<String>) {
        self.notice = message.into();
        self.until = now() + 5500;
    }

    pub fn bind(&mut self, dir: PathBuf, bridge: crate::story::Bridge) {
        self.locked = true;
        self.bridge = Some(bridge);
        self.file = dir.join("settings.json");
        if let Some(data) = settings(&self.file).or_else(|| settings(&dir.join("paper.json"))) {
            self.bid = read_preset(&data, "quickBuy", Self::SIZES.len(), self.bid);
            self.ask = read_preset(&data, "quickSell", Self::PERCENTS.len(), self.ask);
        }
    }

    pub fn apply_story(&mut self, story: Option<(u64, Vec<u8>)>) {
        let session = self.feed.session;
        let active = self.feed.active;
        self.feed = Feed::default();
        self.feed.session = session;
        self.visible(active);
        self.detail = false;
        self.editor = None;
        self.exact = None;
        self.index = 0;
        self.profile_row = 0;
        self.receipt = None;
        self.bank = None;
        self.until = 0;
        let account = story.and_then(|(g, bytes)| {
            self.generation = g;
            self.bridge.as_ref()?;
            if bytes.is_empty() {
                Some(Ledger::default())
            } else {
                crate::snapshot::decode(self.file.parent()?, &bytes)
            }
        });
        self.locked = account.is_none();
        self.wallet = account.unwrap_or_default();
        diag!(
            "story.load generation={} locked={}",
            self.generation,
            self.locked
        );
    }

    fn publish(&mut self, candidate: Ledger, transfer: Option<(i64, i64)>) -> bool {
        use crate::story::Outcome;
        let Some(bridge) = self.bridge.as_ref().filter(|_| !self.locked) else {
            return false;
        };
        let Some(dir) = self.file.parent() else {
            return false;
        };
        match bridge.submit(dir, self.generation, &candidate, &self.wallet, transfer) {
            Outcome::Ok => {
                self.wallet = candidate;
                true
            }
            Outcome::Rejected => {
                self.say("Save or transfer declined");
                false
            }
            Outcome::Uncertain => {
                self.locked = true;
                self.say("Reload your story save");
                false
            }
        }
    }

    fn commit(&mut self, candidate: Option<Ledger>) -> bool {
        if let Some(next) = candidate {
            return self.publish(next, None);
        }
        let result = if self.file.as_os_str().is_empty() {
            Err(("unavailable", 0))
        } else {
            save_settings(&self.file, self.bid, self.ask)
        };
        self.unsaved = result.is_err();
        if let Err((stage, error)) = result {
            diag!("save.failed kind=preset stage={stage} error={error}");
            self.say("Settings kept in memory");
        }
        !self.unsaved
    }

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
        if dollars > source || (!self.deposit && dollars > (crate::story::MAX_BANK - bank) as f64) {
            return None;
        }
        if !(1.0..=crate::story::MAX_BANK as f64).contains(&dollars) {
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

    pub fn finish(&mut self) {
        let Some((order, coin)) = self.feed.result.take() else {
            return;
        };
        diag!("order.response age_ms={}", now().wrapping_sub(order.time));
        if self.locked
            || !self.fresh()
            || now().wrapping_sub(order.time) > 15_000
            || coin.mint != order.mint
            || !(coin.price > 0.0)
        {
            self.say("Quote expired - cancelled");
            return;
        }

        let mut candidate = self.wallet.clone();
        if !candidate.trade(
            order.buy,
            &order.mint,
            &order.symbol,
            order.fraction,
            coin.price,
            coin.liquidity,
            self.feed.rate,
        ) {
            self.say("No fill - check liquidity");
            return;
        }

        if self.commit(Some(candidate)) {
            diag!("order.filled age_ms={}", now().wrapping_sub(order.time));
            let delta = coin.price / order.reference - 1.0;
            if delta < -0.15 {
                self.say(if order.buy {
                    "Caught the dump!"
                } else {
                    "Late exit - dumped!"
                });
            } else {
                let action = if order.buy { "Bought" } else { "Sold" };
                self.say(format!("{action} {}", order.symbol));
            }
        }
    }

    pub fn items(&self) -> Vec<Coin> {
        if self.tab == 0 {
            return self.feed.listing().rows.clone();
        }
        self.wallet
            .positions
            .iter()
            .map(|(mint, position)| {
                self.feed.latest.get(mint).cloned().unwrap_or_else(|| Coin {
                    mint: mint.clone(),
                    symbol: position.symbol.clone(),
                    name: position.symbol.clone(),
                    price: 0.0,
                    cap: 0.0,
                    change: 0.0,
                    liquidity: 0.0,
                })
            })
            .collect()
    }

    pub fn visible(&mut self, show: bool) {
        if !show {
            self.editor = None;
        }
        if show && !self.feed.active {
            self.profile_row = 0;
        }
        if !show && (self.feed.order.is_some() || self.feed.result.is_some()) {
            self.say("Hidden · order cancelled");
        }
        self.feed.visible(show);
    }

    fn set_preset(&mut self, delta: isize) {
        if self.buy {
            self.bid = cycle(self.bid, delta, Self::SIZES.len());
        } else {
            self.ask = cycle(self.ask, delta, Self::PERCENTS.len());
        }
        self.commit(None);
    }

    fn edit_amount(&mut self) {
        self.editor = Some(AmountEdit {
            value: self.exact.unwrap_or(0),
            place: 0,
            typing: false,
        });
        self.until = 0;
        self.receipt = None;
        self.profile_row = 1;
    }
    fn edit_key(&mut self, key: u16) {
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

    pub fn key(&mut self, key: u16) {
        if self.editor.is_some() {
            self.edit_key(key);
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
                self.buy = !self.buy;
            }
            if y != 0 {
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
                self.say("SOL/USD unavailable");
                return;
            }
            let Some((usd, sol)) = self.exchange_quote() else {
                self.say(if self.bank.is_none() {
                    "BuckMe unavailable"
                } else {
                    if self.exact.is_some() {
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
            if self.publish(next, Some((bank, delta))) {
                self.bank = Some(bank + delta);
                if self.deposit {
                    self.say("SOL received")
                } else {
                    self.receipt = Some((usd, now() + 5500));
                    self.say("BuckMe transfer complete")
                }
            }
        }
    }

    fn available(&self) -> bool {
        !self.locked && self.feed.order.is_none() && self.feed.result.is_none()
    }

    fn queue_order(&mut self) {
        if self.feed.dead.contains(&self.feed.focus) {
            self.say("No liquidity");
            return;
        }
        if !self.available() {
            return;
        }
        if !self.fresh() {
            self.say("Waiting for SOL/USD");
            return;
        }
        let Some(coin) = self.feed.latest.get(&self.feed.focus) else {
            self.say("Waiting for fresh price");
            return;
        };
        let stamp = *self.feed.stamps.entry(coin.mint.clone()).or_default();
        if self.feed.quote_failed
            || !(coin.price > 0.0)
            || stamp == 0
            || now().wrapping_sub(stamp) > 20_000
        {
            self.say("Waiting for fresh price");
            return;
        }
        let fraction = if self.buy {
            if self.wallet.sol < self.amount() {
                self.say("Get SOL in Wallet");
                return;
            }
            self.amount() / self.wallet.sol
        } else {
            if !self.wallet.positions.contains_key(&coin.mint) {
                self.say("No position");
                return;
            }
            Self::PERCENTS[self.ask] as f64 / 100.0
        };

        diag!(
            "order.queued side={}",
            if self.buy { "buy" } else { "sell" }
        );
        self.feed.order = Some(Order {
            mint: coin.mint.clone(),
            symbol: coin.symbol.clone(),
            buy: self.buy,
            fraction,
            reference: coin.price,
            time: now(),
        });
    }
}

fn cycle(index: usize, delta: isize, count: usize) -> usize {
    (index as isize + delta).rem_euclid(count as isize) as usize
}

#[cfg(test)]
mod tests {
    #[test]
    fn payout_keeps_fractional_dollars_and_resets_on_load() {
        let dir = Fixture::new();
        let mut a = App::default();
        let b = bind_new(&mut a, &dir);
        a.visible(true);
        for sort in [1, 2, 3, 0] {
            a.key(VK_SPACE);
            assert_eq!(a.feed.sort, sort)
        }
        a.feed.rate = 100.;
        a.feed.rate_at = now();
        a.bank = Some(27);
        a.wallet.sol = 1.234;
        a.key(VK_LEFT);
        a.key(VK_RETURN);
        a.size = 3;
        assert_eq!(a.exchange_quote(), Some((123, 1.23)));
        a.key(VK_UP);
        tick(&b, || a.key(VK_RETURN));
        assert_eq!(a.bank, Some(150));
        assert!(a
            .receipt
            .is_some_and(|(amount, until)| amount == 123 && until > now()));
        assert!((a.wallet.sol - 0.004).abs() < 1e-10);
        assert!(a.exchange_quote().is_none());
        a.feed.order = Some(Order::default());
        a.apply_story(Some((2, Vec::new())));
        assert!(a.receipt.is_none() && a.bank.is_none() && a.feed.order.is_none());
        assert_eq!(a.wallet.sol, 0.);
    }
    #[test]
    fn market_tabs_isolate_lists_and_orders() {
        let dir = Fixture::new();
        let mut a = App::default();
        let bridge = bind_new(&mut a, &dir);
        let mut bytes = Vec::new();
        a.visible(true);
        a.feed.rate = 100.;
        a.feed.rate_at = now();
        a.wallet.sol = 2.;
        a.key(VK_PRIOR);
        assert_eq!(a.feed.section, 2);
        a.key(VK_TAB);
        for (i, id) in [
            "kraken:XBTUSD",
            "XsbEhLAtcf6HdfpFZ5xEMdqW8nfAvcsP5bdudRLJzJp",
        ]
        .iter()
        .enumerate()
        {
            a.key(VK_TAB);
            assert_eq!(a.feed.section, i + 1);
            let mut coin = Coin {
                mint: id.to_string(),
                symbol: "test".into(),
                price: 100.,
                liquidity: 1e6,
                ..Default::default()
            };
            a.feed.lists[i + 1].rows.push(coin.clone());
            a.feed.record(coin.clone(), now());
            a.key(VK_RETURN);
            a.key(VK_TAB);
            assert_eq!(a.feed.focus, *id);
            assert_eq!(a.feed.section, i + 1);
            a.key(VK_RETURN);
            let order = a.feed.order.take().unwrap();
            a.key(VK_R);
            a.key(VK_TAB);
            coin.price = 101.;
            a.feed.record(coin.clone(), now());
            a.feed.result = Some((order, coin));
            bytes = tick(&bridge, || a.finish());
            assert!(a.wallet.positions.contains_key(*id));
            assert!(a.items().is_empty());
            a.key(VK_PRIOR);
            assert_eq!(a.items()[0].price, 101.);
        }
        a.key(VK_RIGHT);
        a.key(VK_TAB);
        assert_eq!(a.feed.section, 2);
        assert_eq!(a.items().len(), 2);
        let mut restored = App::default();
        restored.bind(dir.0.clone(), bridge);
        restored.apply_story(Some((2, bytes)));
        assert_eq!(restored.wallet.history.len(), 2);
        assert_eq!(restored.wallet.positions.len(), 2);
    }
    use super::*;
    use crate::story::{Bridge, Outcome};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::time::Duration;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            static NEXT_FIXTURE: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "pumpdump-test-{}-{}-{}",
                std::process::id(),
                now(),
                NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&dir).unwrap();
            Self(dir)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn bind_new(app: &mut App, dir: &Fixture) -> Bridge {
        let bridge = Bridge::default();
        app.bind(dir.0.clone(), bridge.clone());
        app.apply_story(Some((1, Vec::new())));
        app.bank = Some(1000);
        bridge
    }

    fn tick(bridge: &Bridge, operation: impl FnOnce()) -> Vec<u8> {
        let finished = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| {
                let mut bytes = Vec::new();
                while !finished.load(Ordering::Acquire) {
                    bridge.process(|job| {
                        bytes.clone_from(&job.bytes);
                        Outcome::Ok
                    });
                    std::thread::sleep(Duration::from_millis(1));
                }
                bytes
            });
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(operation));
            finished.store(true, Ordering::Release);
            let bytes = worker.join().unwrap();
            if let Err(error) = result {
                std::panic::resume_unwind(error);
            }
            assert!(!bytes.is_empty());
            bytes
        })
    }

    #[test]
    fn ledger_transactions_and_json() {
        let mut ledger = Ledger::default();
        ledger.sol = 5.0;

        assert!(!ledger.trade(true, "mint", "COIN", 1.0, 2.0, 0.0, 100.0));
        assert!(!ledger.trade(true, "mint", "COIN", 1.0, f64::INFINITY, 10000.0, 100.0));
        assert!(ledger.trade(true, "mint", "COIN", 0.5, 2.0, 10000.0, 100.0));
        assert_eq!(ledger.sol, 2.5);
        let position = ledger.positions["mint"].clone();
        let net_input = 250.0 * 0.997;
        let expected_units = net_input / (1.0 + net_input / 5000.0) / 2.0;
        assert!((position.units - expected_units).abs() < 1e-10);
        assert_eq!(position.cost_sol, 2.5);

        assert!(ledger.trade(false, "mint", "COIN", 0.5, 2.0, 10000.0, 100.0));
        assert_eq!(ledger.positions["mint"].units, position.units / 2.0);
        assert_eq!(ledger.positions["mint"].cost_sol, position.cost_sol / 2.0);
        assert!((2.5..3.75).contains(&ledger.sol));

        let snapshot = serde_json::to_string(&ledger).unwrap();
        let data = serde_json::from_str(&snapshot).unwrap();
        let mut restored = Ledger::from_json(&data).unwrap();
        assert_eq!(serde_json::to_string(&restored).unwrap(), snapshot);
        assert!(serde_json::from_str::<Value>("invalid JSON").is_err());
        for malformed in [
            r#"{"sol":0,"positions":{"bad":{"symbol":"BAD","units":-2,"costSol":0}}}"#,
            r#"{"sol":0,"positions":{"bad":{"symbol":"BAD","units":0,"costSol":0}}}"#,
            r#"{"sol":true,"positions":{}}"#,
            r#"{"sol":0,"positions":[]}"#,
        ] {
            assert!(Ledger::from_json(&serde_json::from_str(malformed).unwrap()).is_none());
        }

        assert!(restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
        assert!(restored.positions.is_empty());
        assert!(!restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
        assert!((2.5..5.0).contains(&restored.sol));
    }

    #[test]
    fn navigation_exchange_dump_and_hide() {
        let dir = Fixture::new();
        let mut app = App::default();
        let bridge = bind_new(&mut app, &dir);
        app.visible(true);
        app.feed.lists[0].list_failed = true;
        app.feed.rate_failed = true;
        app.key(VK_LEFT);
        app.key(VK_UP);
        app.key(VK_RETURN);
        assert_eq!(app.wallet.sol, 0.0);
        assert_eq!(app.notice, "SOL/USD unavailable");

        app.key(VK_RIGHT);
        app.feed.lists[0].list_failed = false;
        app.feed.rate_failed = false;
        app.feed.rate = 100.0;
        app.feed.rate_at = now();
        let mut coin = Coin {
            mint: "mint".to_owned(),
            symbol: "COIN".to_owned(),
            name: "Coin fixture".to_owned(),
            price: 0.000134,
            cap: 134000.0,
            change: 12.4,
            liquidity: 50000.0,
        };
        app.feed.lists[0].rows.push(coin.clone());
        app.feed.record(coin.clone(), now());
        app.key(VK_LEFT);
        assert_eq!(app.tab, 3);
        app.key(VK_LEFT);
        assert_eq!(app.tab, 2);
        app.key(VK_RETURN);
        assert!(app.presets);
        app.key(VK_DOWN);
        app.key(VK_RETURN);
        assert_eq!(app.amount(), 0.25);
        app.key(VK_UP);
        app.key(VK_RETURN);
        app.key(VK_RIGHT);
        app.key(VK_UP);
        assert_eq!(app.exchange_quote(), Some((250, 2.5)));
        let before_buy = tick(&bridge, || app.key(VK_RETURN));
        assert_eq!(app.bank, Some(750));
        assert_eq!(app.wallet.sol, 2.5);

        app.key(VK_RIGHT);
        app.key(VK_RETURN);
        assert!(app.detail && app.feed.order.is_none());
        app.key(VK_RETURN);
        let buy = app.feed.order.take().unwrap();
        app.feed.result = Some((buy, coin.clone()));
        tick(&bridge, || app.finish());
        assert_eq!(app.wallet.positions.len(), 1);
        assert_eq!(app.wallet.sol, 2.25);

        app.key(VK_R);
        app.key(VK_RIGHT);
        app.key(VK_RETURN);
        assert!(app.detail && !app.buy);
        app.key(VK_RETURN);
        let sell = app.feed.order.take().unwrap();
        assert_eq!(sell.fraction, 1.0);
        coin.price *= 0.01;
        app.feed.result = Some((sell, coin.clone()));
        let after_sell = tick(&bridge, || app.finish());
        assert!(app.wallet.positions.is_empty());
        assert!(app.wallet.sol < 2.26);
        assert_eq!(app.notice, "Late exit - dumped!");

        let mut restored = App::default();
        restored.bind(dir.0.clone(), bridge);
        restored.apply_story(Some((2, after_sell.clone())));
        assert_eq!(restored.wallet.history.len(), 2);
        restored.apply_story(Some((3, before_buy)));
        assert_eq!(restored.wallet.sol, 2.5);
        assert!(restored.wallet.history.is_empty());
        restored.apply_story(Some((4, after_sell)));
        assert!(!restored.locked);
        assert_eq!(restored.wallet.sol, app.wallet.sol);
        assert_eq!(restored.bid, app.bid);
        assert_eq!(restored.wallet.history.len(), 2);
        restored.visible(true);
        restored.key(VK_RIGHT);
        restored.key(VK_RIGHT);
        restored.key(VK_UP);
        assert_eq!(restored.profile_row, 2);
        restored.key(VK_DOWN);
        assert_eq!(restored.profile_row, 0);
        restored.key(VK_R);
        assert!(!restored.feed.active);

        app.key(VK_LEFT);
        app.key(VK_RETURN);
        assert!(app.feed.order.is_some());
        app.feed.icons.insert(coin.mint.clone(), vec![0; 9216]);
        app.feed.wanted.insert(coin.mint.clone());
        app.visible(false);
        assert!(app.feed.order.is_none() && !app.feed.active);
        assert!(app.feed.icons.is_empty() && app.feed.wanted.is_empty());
        assert_eq!(app.notice, "Hidden · order cancelled");
        app.visible(true);
        app.key(VK_RETURN);
        assert!(app.feed.order.is_none());
    }

    #[test]
    fn settings_only_migration_and_invalid_story_load() {
        let dir = Fixture::new();
        fs::write(
            dir.file("paper.json"),
            r#"{"positions":{"token":{"costSol":0.125,"symbol":"OLD","units":12.5}},"quickBuy":3,"quickSell":2.0,"sol":2,"usd":675.25}"#,
        ).unwrap();
        let mut app = App::default();
        let bridge = bind_new(&mut app, &dir);
        assert_eq!((app.bid, app.ask), (3, 3));
        assert_eq!(app.wallet.sol, 0.0);
        assert!(app.wallet.positions.is_empty());

        fs::create_dir(dir.file("settings.json.tmp")).unwrap();
        app.bid = 4;
        assert!(!app.commit(None));
        assert!(app.unsaved);
        assert_eq!(app.amount(), 0.5);
        fs::remove_dir(dir.file("settings.json.tmp")).unwrap();
        assert!(app.commit(None));
        assert!(!app.unsaved);
        let data: Value =
            serde_json::from_slice(&fs::read(dir.file("settings.json")).unwrap()).unwrap();
        assert_eq!(data, serde_json::json!({"quickBuy": 4, "quickSell": 3}));

        let mut restored = App::default();
        restored.bind(dir.0.clone(), bridge);
        assert_eq!((restored.bid, restored.ask), (4, 3));
        restored.apply_story(Some((2, b"invalid snapshot".to_vec())));
        assert!(restored.locked);
        assert_eq!(restored.amount(), 0.5);
        restored.apply_story(Some((3, Vec::new())));
        assert!(!restored.locked);
        assert!(restored.wallet.positions.is_empty());
        assert_eq!(restored.amount(), 0.5);
    }

    #[test]
    fn history_legacy_partial_sale_and_reload() {
        let old = serde_json::json!({"sol": 5, "positions": {}});
        let mut ledger = Ledger::from_json(&old).unwrap();
        assert_eq!(ledger.realized_sol, 0.0);
        assert!(ledger.history.is_empty());
        assert!(ledger.trade(true, "a", "AAA", 0.4, 1., 1e6, 100.));
        assert!(ledger.trade(true, "a", "AAA", 0.5, 2., 1e6, 100.));
        assert_eq!(ledger.history[0].sol, 2.);
        assert_eq!(ledger.history[1].pnl_sol, 0.);
        let units = ledger.positions["a"].units;
        assert!(ledger.trade(false, "a", "AAA", 0.25, 4., 1e6, 100.));
        let sale = &ledger.history[2];
        assert!(!sale.buy && sale.pnl_sol > 0.);
        assert_eq!(sale.units, units / 4.);
        assert!((sale.pnl_sol - (sale.sol - 3.5 / 4.)).abs() < 1e-12);
        assert_eq!(ledger.realized_sol, sale.pnl_sol);
        let dir = Fixture::new();
        let bytes = crate::snapshot::encode(&dir.0, &ledger).unwrap();
        let mut restored = crate::snapshot::decode(&dir.0, &bytes).unwrap();
        let mut data = serde_json::to_value(&ledger).unwrap();
        assert_eq!(restored.history, ledger.history);
        assert_eq!(restored.realized_sol, ledger.realized_sol);
        assert!(restored.trade(false, "a", "AAA", 1., 0.01, 1e6, 100.));
        assert!(restored.history[3].pnl_sol < 0.);
        assert!((restored.realized_sol - (restored.sol - 5.)).abs() < 1e-12);
        assert!(!restored.trade(false, "a", "AAA", 1., 1., 1e6, 100.));
        assert_eq!(restored.history.len(), 4);
        data["history"][0]["pnlSol"] = Value::from(1.);
        assert!(Ledger::from_json(&data).is_none());
    }

    #[test]
    fn history_rollover_preserves_lifetime_realized_total() {
        let mut ledger = Ledger::default();
        ledger.sol = 10.;
        for n in 0..=HISTORY_LIMIT / 2 {
            let mint = n.to_string();
            assert!(ledger.trade(true, &mint, "COIN", 0.01, 1., 1e6, 100.));
            assert!(ledger.trade(false, &mint, "COIN", 1., 1.5, 1e6, 100.));
        }
        assert_eq!(ledger.history.len(), HISTORY_LIMIT);
        assert_eq!(ledger.history[0].mint, "1");
        assert!((ledger.realized_sol - (ledger.sol - 10.)).abs() < 1e-10);
    }
}
