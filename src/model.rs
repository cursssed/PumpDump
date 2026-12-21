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
    VK_DOWN, VK_LEFT, VK_PRIOR, VK_R, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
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
    pub usd: f64,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            positions: BTreeMap::new(),
            history: Vec::new(),
            realized_sol: 0.0,
            sol: 0.0,
            usd: 1000.0,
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
    pub fn exchange(&mut self, buy_sol: bool, fraction: f64, sol_usd: f64) -> bool {
        if !valid_fraction(fraction) || !positive(sol_usd) {
            return false;
        }

        let (source, target) = if buy_sol {
            (&mut self.usd, &mut self.sol)
        } else {
            (&mut self.sol, &mut self.usd)
        };
        let spent = *source * fraction;
        let received = if buy_sol {
            spent / sol_usd
        } else {
            spent * sol_usd
        };
        if !positive(spent) || *source - spent >= *source || !can_credit(*target, received) {
            return false;
        }

        *source -= spent;
        *target += received;
        true
    }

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

    fn from_json(data: &Value) -> Option<Self> {
        let usd = read_number(data.get("usd")?)?;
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
            usd,
            sol,
            positions,
        })
    }
}

pub struct App {
    pub feed: Feed,
    pub wallet: Ledger,
    pub file: PathBuf,
    pub locked: bool,
    pub detail: bool,
    pub buy: bool,
    pub tab: usize,
    pub index: usize,
    pub size: usize,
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
            detail: false,
            buy: true,
            tab: 0,
            index: 0,
            size: 1,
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

fn read_wallet(file: &Path) -> Option<(Ledger, Value)> {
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
    let data = serde_json::from_slice(bytes).ok()?;
    Some((Ledger::from_json(&data)?, data))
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

fn save_wallet(
    path: &Path,
    wallet: &Ledger,
    bid: usize,
    ask: usize,
) -> Result<(), (&'static str, i32)> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let mut data = serde_json::to_value(wallet).map_err(|_| ("serialize", 0))?;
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
            && self.feed.rate > 0.0
            && now().wrapping_sub(self.feed.rate_at) < 150_000
    }

    pub fn say(&mut self, message: impl Into<String>) {
        self.notice = message.into();
        self.until = now() + 5500;
    }

    pub fn load(&mut self, path: PathBuf) {
        self.file = path;
        let metadata = match fs::metadata(&self.file) {
            Ok(metadata) => metadata,
            Err(error) => {
                self.locked = error.kind() != io::ErrorKind::NotFound;
                return;
            }
        };
        self.locked = true;
        if metadata.len() > MAX_WALLET_BYTES {
            return;
        }
        let Some((wallet, data)) = read_wallet(&self.file) else {
            return;
        };
        self.wallet = wallet;
        self.bid = read_preset(&data, "quickBuy", Self::SIZES.len(), self.bid);
        self.ask = read_preset(&data, "quickSell", Self::PERCENTS.len(), self.ask);
        self.locked = false;
    }

    fn commit(&mut self, candidate: Option<Ledger>) -> bool {
        let started = std::time::Instant::now();
        let settings = candidate.is_none();
        let kind = if settings { "preset" } else { "wallet" };

        let result = if self.locked || self.file.as_os_str().is_empty() {
            Err(("unavailable", 0))
        } else {
            save_wallet(
                &self.file,
                candidate.as_ref().unwrap_or(&self.wallet),
                self.bid,
                self.ask,
            )
        };
        if let Err((_stage, _error)) = result {
            diag!(
                "save.failed kind={kind} stage={_stage} error={_error} ms={:.2}",
                started.elapsed().as_secs_f64() * 1000.0
            );
            if settings {
                self.unsaved = true;
                self.say("Settings kept in memory");
            } else {
                self.say("Save failed - cancelled");
            }
            return false;
        }

        diag!(
            "save.ok kind={kind} ms={:.2}",
            started.elapsed().as_secs_f64() * 1000.0
        );
        self.unsaved = false;
        if let Some(wallet) = candidate {
            self.wallet = wallet;
        }
        true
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

    pub fn key(&mut self, key: u16) {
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
            self.size = cycle(self.size, 1, Self::PERCENTS.len());
        } else if self.available() {
            if !self.fresh() {
                self.say("SOL/USD unavailable");
                return;
            }
            let mut next = self.wallet.clone();
            if !next.exchange(self.deposit, self.fraction(), self.feed.rate) {
                self.say("Insufficient balance");
            } else if self.commit(Some(next)) {
                self.say(if self.deposit {
                    "Converted to SOL"
                } else {
                    "Converted to USD"
                });
            }
        }
    }

    fn available(&self) -> bool {
        !self.locked && self.feed.order.is_none() && self.feed.result.is_none()
    }

    fn queue_order(&mut self) {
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
    fn market_tabs_isolate_lists_and_orders() {
        let dir = Fixture::new();
        let mut a = App::default();
        a.load(dir.file("markets.json"));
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
            a.finish();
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
        restored.load(a.file.clone());
        assert_eq!(restored.wallet.history.len(), 2);
        assert_eq!(restored.wallet.positions.len(), 2);
    }
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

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

    #[test]
    fn ledger_transactions_and_json() {
        let mut ledger = Ledger::default();
        assert_eq!(ledger.usd, 1000.0);
        assert!(!ledger.exchange(false, 1.0, 100.0));
        assert!(!ledger.exchange(true, 1.01, 100.0));
        assert!(ledger.exchange(true, 0.5, 100.0));
        assert_eq!((ledger.usd, ledger.sol), (500.0, 5.0));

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
            r#"{"usd":4,"sol":0,"positions":{"bad":{"symbol":"BAD","units":-2,"costSol":0}}}"#,
            r#"{"usd":4,"sol":0,"positions":{"bad":{"symbol":"BAD","units":0,"costSol":0}}}"#,
            r#"{"usd":true,"sol":0,"positions":{}}"#,
            r#"{"usd":4,"sol":0,"positions":[]}"#,
        ] {
            assert!(Ledger::from_json(&serde_json::from_str(malformed).unwrap()).is_none());
        }

        assert!(restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
        assert!(restored.positions.is_empty());
        assert!(!restored.trade(false, "mint", "COIN", 1.0, 2.0, 10000.0, 100.0));
        assert!(restored.exchange(false, 1.0, 100.0));
        assert_eq!(restored.sol, 0.0);
        assert!((500.0..1000.0).contains(&restored.usd));
    }

    #[test]
    fn navigation_exchange_dump_and_hide() {
        let dir = Fixture::new();
        let mut app = App::default();
        app.load(dir.file("wallet.json"));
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
        app.key(VK_RETURN);
        assert_eq!(app.wallet.sol, 2.5);

        app.key(VK_RIGHT);
        app.key(VK_RETURN);
        assert!(app.detail && app.feed.order.is_none());
        app.key(VK_RETURN);
        let buy = app.feed.order.take().unwrap();
        app.feed.result = Some((buy, coin.clone()));
        app.finish();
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
        app.finish();
        assert!(app.wallet.positions.is_empty());
        assert!(app.wallet.sol < 2.26);
        assert_eq!(app.notice, "Late exit - dumped!");

        let mut restored = App::default();
        restored.load(app.file.clone());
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
    fn failed_save_keeps_settings_and_wallet_recovers() {
        let dir = Fixture::new();
        let mut apps = App::default();
        apps.visible(true);
        apps.load(dir.file("blocked.json"));
        fs::create_dir(dir.file("blocked.json.tmp")).unwrap();
        apps.feed.rate = 100.0;
        apps.feed.rate_at = now();

        apps.key(VK_LEFT);
        apps.key(VK_LEFT);
        apps.key(VK_RETURN);
        apps.key(VK_DOWN);
        apps.key(VK_RETURN);
        assert_eq!(apps.amount(), 0.25);
        assert!(apps.unsaved);
        assert_eq!(apps.notice, "Settings kept in memory");

        apps.key(VK_UP);
        apps.key(VK_RETURN);
        apps.key(VK_RIGHT);
        apps.key(VK_UP);
        apps.key(VK_RETURN);
        assert_eq!((apps.wallet.usd, apps.wallet.sol), (1000.0, 0.0));
        assert_eq!(apps.notice, "Save failed - cancelled");
        assert!(!apps.file.exists());

        apps.locked = true;
        apps.key(VK_RIGHT);
        assert_eq!(apps.tab, 0);
        apps.key(VK_LEFT);
        apps.key(VK_LEFT);
        apps.key(VK_RETURN);
        apps.key(VK_DOWN);
        apps.key(VK_RETURN);
        assert_eq!(apps.amount(), 0.5);
        assert!(apps.unsaved);
        apps.load(dir.file("recovered.json"));
        apps.key(VK_RETURN);
        let mut recovered = App::default();
        recovered.load(apps.file.clone());
        assert!(!recovered.locked && !apps.unsaved);
        assert_eq!(recovered.amount(), 1.0);
    }

    #[test]
    fn legacy_wallet_schema_and_invalid_preset_fallbacks() {
        let dir = Fixture::new();
        let mut app = App::default();
        let file = dir.file("simulated-legacy.json");
        fs::write(
            &file,
            "\u{feff}{\"positions\":{\"token\":{\"costSol\":0.125,\"symbol\":\"OLD\",\"units\":12.5}},\"quickBuy\":3,\"quickSell\":2.0,\"sol\":2,\"usd\":675.25}",
        ).unwrap();
        app.load(file.clone());
        assert!(!app.locked);
        assert_eq!((app.wallet.usd, app.wallet.sol), (675.25, 2.0));
        assert_eq!(app.wallet.positions["token"].cost_sol, 0.125);
        assert_eq!((app.bid, app.ask), (3, 3));
        assert!(app.commit(None));
        let data: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(data["positions"]["token"]["symbol"], "OLD");
        assert_eq!(data["positions"]["token"]["costSol"], 0.125);
        assert_eq!(data["quickBuy"], 3);
        assert_eq!(data["quickSell"], 3);

        fs::write(&file, r#"{"positions":{},"sol":0,"usd":-1}"#).unwrap();
        app.load(file.clone());
        assert!(app.locked);
        assert_eq!(app.wallet.usd, 675.25);
        assert!(!app.commit(None));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"positions":{},"sol":0,"usd":-1}"#
        );
    }

    #[test]
    fn history_legacy_partial_sale_and_reload() {
        let old = serde_json::json!({"usd": 0, "sol": 5, "positions": {}});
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
        let file = dir.file("history.json");
        save_wallet(&file, &ledger, 0, 0).unwrap();
        let (mut restored, mut data) = read_wallet(&file).unwrap();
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
        assert!(ledger.exchange(true, 1., 100.));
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
