//! BuckMe access on the VISE script tick. Never retry a failed transaction as a raw debit.
use super::StoryHost;
use super::{
    handset::Natives,
    story::{settled, MAX_BANK, MAX_TOTAL},
};

const BALANCE: u64 = 0x5649534542414E4B;
const ROOM: u64 = 0x56495345424B524D;
const CREDIT: u64 = 0x56495345424B4352;
const DEBIT: u64 = 0x56495345424B4442;
const CASH: u64 = 0x5649534543415331;
const PATHS: [u64; 2] = [0x545AA73A, 0x3CC9BCDC];
const NOT_FOUND: u32 = 6; // VISE_ERR_NOT_FOUND in sdk/include/vise.h

pub(super) struct Bank<F>(F);

impl StoryHost<'_> {
    pub(super) fn bank(&self) -> Option<Bank<impl Fn(u64, &[u64]) -> Result<i64, u32> + '_>> {
        let n = unsafe { Natives::from_host(self.host) }?;
        Some(Bank(move |hash, args: &[u64]| n.bank_value(hash, args)))
    }
}

impl<F: Fn(u64, &[u64]) -> Result<i64, u32>> Bank<F> {
    fn amount(&self, hash: u64, args: &[u64]) -> Option<i64> {
        (self.0)(hash, args)
            .ok()
            .filter(|v| (0..=MAX_BANK).contains(v))
    }
    /// The error keeps the raw native result for diagnostics.
    pub(super) fn read(&self) -> Result<i64, Result<i64, u32>> {
        match (self.0)(BALANCE, &[0]) {
            Ok(v) if (0..=MAX_TOTAL).contains(&v) => Ok(v),
            // Issue #2: only a missing native permits fallback.
            // VISE offers the total only if the game's sum function passes its
            // byte check. The per-stack native is checked separately.
            Err(NOT_FOUND) => self.buckets().map(|[a, b]| a + b).ok_or(Err(NOT_FOUND)),
            other => Err(other),
        }
    }
    /// Status of every read-only bank native, without any amounts.
    pub(super) fn probe(&self) -> String {
        let status = |hash, args: &[u64]| match (self.0)(hash, args) {
            Ok(v) if (0..=if hash == BALANCE { MAX_TOTAL } else { MAX_BANK }).contains(&v) => {
                "ok".to_owned()
            }
            Ok(_) => "invalid".to_owned(),
            Err(code) => format!("err{code}"),
        };
        format!(
            "total={} room={} stack0={} stack1={}",
            status(BALANCE, &[0]),
            status(ROOM, &[]),
            status(CASH, &[PATHS[0], 0]),
            status(CASH, &[PATHS[1], 0]),
        )
    }
    pub(super) fn balance(&self) -> Option<i64> {
        self.read().ok()
    }
    pub(super) fn room(&self) -> Option<i64> {
        self.amount(ROOM, &[])
    }
    pub(super) fn transfer(&self, before: i64, delta: i64) -> Option<i64> {
        settled(before, delta)?;
        if self.balance()? != before {
            return None;
        }
        if delta > 0 {
            return self.amount(CREDIT, &[delta as u64]);
        }
        self.debit(before, -delta)
    }

    // @kgbcupcake, https://github.com/cursssed/PumpDump/issues/1
    // Original adaptation 1816110, VISE integration d103fc4.
    // BuckMe shows both pathsets. Checking the primary alone rejected valid
    // purchases on split balances. VISE 0.9.5 lacks BANK_DEBIT, so only
    // NOT_FOUND permits raw writes. Retrying an ambiguous native result could
    // debit the same funds twice while the game is still posting the first debit.
    fn debit(&self, before: i64, amount: i64) -> Option<i64> {
        match (self.0)(DEBIT, &[amount as u64]) {
            // VISE books the balance asynchronously. Only the full receipt confirms it.
            Ok(taken) if taken == amount => Some(before - amount),
            Err(NOT_FOUND) => self.debit_bank_buckets(before, amount),
            other => {
                diag!("bank.debit declined code={:?}", other.err());
                None
            }
        }
    }

    fn buckets(&self) -> Option<[i64; 2]> {
        Some([self.cash(0, 0)?, self.cash(1, 0)?])
    }
    fn cash(&self, i: usize, delta: i64) -> Option<i64> {
        self.amount(CASH, &[PATHS[i], delta as u64])
    }

    fn debit_bank_buckets(&self, total: i64, amount: i64) -> Option<i64> {
        let before = self.buckets()?;
        if before[0] + before[1] != total {
            return None;
        }
        // Prefer a single write. For a split, keep the first stack alive for
        // rollback when possible (VISE 0.9.5 cannot recreate an empty bank stack).
        let first = if amount <= before[0] {
            amount
        } else if amount <= before[1] {
            0
        } else {
            (before[0] - 1).max(amount - before[1])
        };
        let takes = [first, amount - first];
        let mut expected = before;
        for (i, take) in takes.into_iter().enumerate() {
            if take == 0 {
                continue;
            }
            expected[i] -= take;
            if self.cash(i, -take) != Some(expected[i]) {
                self.restore(before, expected);
                return None;
            }
        }
        if self.buckets() == Some(expected) && self.balance() == Some(total - amount) {
            Some(total - amount)
        } else {
            self.restore(before, expected);
            None
        }
    }

    fn restore(&self, before: [i64; 2], expected: [i64; 2]) {
        // Only undo observed writes. Never overwrite an unexpected external change.
        // story::apply locks trading if the original total cannot be confirmed.
        for i in (0..2).rev() {
            if before[i] != expected[i] && self.cash(i, 0) == Some(expected[i]) {
                let _ = self.cash(i, before[i] - expected[i]);
            }
        }
        let restored = self.buckets() == Some(before);
        diag!("bank.legacy rollback restored={restored}");
    }
}

#[cfg(test)]
mod tests;
