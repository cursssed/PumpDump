//! Workers prepare immutable snapshots. Only the VISE script tick can publish one
//! and move BuckMe funds. The worker never exposes an unacknowledged balance.
use crate::{domain::Ledger, storage::snapshot};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// Limit for one transfer and for the balance after a credit.
pub const MAX_BANK: i64 = 999_999_999;
/// BuckMe is the sum of several stacks, so its total can exceed MAX_BANK.
/// Stay within the integers f64 represents exactly.
pub const MAX_TOTAL: i64 = 1 << 53;
/// Balance after a transfer. Only a credit has to fit under the bank limit.
pub fn settled(before: i64, delta: i64) -> Option<i64> {
    let after = before.checked_add(delta)?;
    let valid = if delta > 0 {
        after <= MAX_BANK
    } else {
        delta >= -MAX_BANK && after >= 0
    };
    (delta != 0 && valid).then_some(after)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ok,
    Rejected,
    Uncertain,
}
pub struct Job {
    pub generation: u64,
    pub bytes: Vec<u8>,
    prior: Vec<u8>,
    pub transfer: Option<(i64, i64)>, // previous balance, signed bank delta
    answer: mpsc::Sender<Outcome>,
}
#[derive(Clone, Default)]
pub struct Bridge(Arc<Mutex<Option<Job>>>);
impl Bridge {
    pub fn submit(
        &self,
        dir: &Path,
        generation: u64,
        ledger: &Ledger,
        prior: &Ledger,
        transfer: Option<(i64, i64)>,
    ) -> Outcome {
        let Some(bytes) = snapshot::encode(dir, ledger) else {
            return Outcome::Rejected;
        };
        let prior = if transfer.is_some() {
            let Some(bytes) = snapshot::encode(dir, prior) else {
                return Outcome::Rejected;
            };
            bytes
        } else {
            Vec::new()
        };
        let (answer, rx) = mpsc::channel();
        *self.0.lock().unwrap() = Some(Job {
            generation,
            bytes,
            transfer,
            answer,
            prior,
        });
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(result) => result,
            Err(_) => {
                // tick holds this lock through the acknowledgement. A timed-out job
                // is either withdrawn now or has already completed.
                if self.0.lock().unwrap().take().is_some() {
                    Outcome::Rejected
                } else {
                    rx.try_recv().unwrap_or(Outcome::Uncertain)
                }
            }
        }
    }
    pub fn process(&self, apply: impl FnOnce(&Job) -> Outcome) {
        if let Ok(mut slot) = self.0.try_lock() {
            if let Some(job) = slot.take() {
                let result = apply(&job);
                diag!(
                    "story.commit generation={} exchange={} status={result:?}",
                    job.generation,
                    job.transfer.is_some()
                );
                let _ = job.answer.send(result);
            }
        }
    }
}

pub trait Backend {
    fn set(&self, generation: u64, data: &[u8]) -> bool;
    fn balance(&self) -> Option<i64>;
    fn room(&self) -> Option<i64>;
    fn transfer(&self, before: i64, delta: i64) -> Option<i64>; // credit returns amount, debit returns balance
}
pub fn apply(host: &impl Backend, job: &Job, generation: u64, previous: &[u8]) -> Outcome {
    use Outcome::*;
    if generation != job.generation {
        return Rejected;
    }
    if let Some((before, delta)) = job.transfer {
        if host.balance() != Some(before)
            || settled(before, delta).is_none()
            || (delta > 0 && host.room().is_none_or(|room| room < delta))
        {
            return Rejected;
        }
    }
    // VISE rejects a write during a load or if the generation changed.
    if !host.set(generation, &job.bytes) {
        return Rejected;
    }
    let Some((before, delta)) = job.transfer else {
        return Ok;
    };
    let result = host.transfer(before, delta);
    let expected = if delta > 0 { delta } else { before + delta };
    if result == Some(expected) {
        return Ok;
    }
    // A definite refusal can be undone. Never replay a possibly committed credit.
    let unchanged = host.balance() == Some(before);
    if unchanged
        && host.set(
            generation,
            if previous.is_empty() {
                &job.prior
            } else {
                previous
            },
        )
    {
        return Rejected;
    }
    Uncertain
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    #[derive(Default)]
    struct Bank {
        cash: Cell<i64>,
        capacity: i64,
        refuse: bool,
        readonly: bool,
        staged: RefCell<Vec<u8>>,
        lost_ack: bool,
    }
    impl Backend for Bank {
        fn set(&self, _: u64, data: &[u8]) -> bool {
            if self.readonly {
                return false;
            }
            self.staged.replace(data.to_vec());
            true
        }
        fn balance(&self) -> Option<i64> {
            Some(self.cash.get())
        }
        fn room(&self) -> Option<i64> {
            Some(self.capacity)
        }
        fn transfer(&self, _: i64, d: i64) -> Option<i64> {
            if self.refuse {
                return None;
            }
            self.cash.set(self.cash.get() + d);
            if self.lost_ack {
                return None;
            }
            Some(if d > 0 { d } else { self.cash.get() })
        }
    }
    fn transfer(before: i64, d: i64) -> Job {
        Job {
            generation: 7,
            bytes: vec![8],
            prior: vec![7],
            transfer: Some((before, d)),
            answer: mpsc::channel().0,
        }
    }
    #[test]
    fn exchange_checks_generation_balance_capacity_and_write() {
        let b = Bank {
            cash: Cell::new(100),
            capacity: 20,
            ..Default::default()
        };
        for (gen, before, d) in [
            (6, 100, -1),
            (7, 99, -1),
            (7, 100, -101),
            (7, 100, 21),
            (7, 100, 0),
        ] {
            assert_eq!(apply(&b, &transfer(before, d), gen, &[]), Outcome::Rejected);
        }
        assert!(b.staged.borrow().is_empty());
        assert_eq!(apply(&b, &transfer(100, -20), 7, &[]), Outcome::Ok);
        assert_eq!(b.cash.get(), 80);
        assert_eq!(apply(&b, &transfer(80, 20), 7, &[8]), Outcome::Ok);
        assert_eq!(b.cash.get(), 100);
        let b = Bank {
            readonly: true,
            ..b
        };
        assert_eq!(apply(&b, &transfer(100, -20), 7, &[]), Outcome::Rejected);
        assert_eq!(b.cash.get(), 100);
    }
    #[test]
    fn balance_above_the_limit_can_be_spent_but_not_credited() {
        let total = MAX_BANK + 500;
        let b = Bank {
            cash: Cell::new(total),
            capacity: MAX_BANK,
            ..Default::default()
        };
        for d in [1, -MAX_BANK - 1] {
            assert_eq!(apply(&b, &transfer(total, d), 7, &[]), Outcome::Rejected);
        }
        assert_eq!(apply(&b, &transfer(total, -MAX_BANK), 7, &[]), Outcome::Ok);
        assert_eq!(b.cash.get(), 500);
    }
    #[test]
    fn refusal_restores_blob_and_ambiguous_credit_is_never_replayed() {
        let b = Bank {
            cash: Cell::new(50),
            capacity: 50,
            refuse: true,
            ..Default::default()
        };
        for (old, expected) in [(&[][..], 7), (&[4][..], 4)] {
            assert_eq!(apply(&b, &transfer(50, 10), 7, old), Outcome::Rejected);
            assert_eq!(*b.staged.borrow(), [expected]);
        }
        let b = Bank {
            refuse: false,
            lost_ack: true,
            ..b
        };
        assert_eq!(apply(&b, &transfer(50, 10), 7, &[4]), Outcome::Uncertain);
        assert_eq!(b.cash.get(), 60);
        assert_eq!(*b.staged.borrow(), [8]);
    }
}
