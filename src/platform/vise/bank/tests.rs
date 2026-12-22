use super::*;
use std::cell::Cell;

#[test]
fn legacy_split_and_empty_buckets() {
    for before in [
        [700, 276],
        [0, 976],
        [976, 0],
        [1, 975],
        [975, 1],
        [276, 700],
    ] {
        for amount in 1..=976 {
            let state = Cell::new(before);
            let writes = Cell::new(0);
            let bank = Bank(|hash, args: &[u64]| {
                let mut values = state.get();
                match hash {
                    BALANCE => Ok(values[0] + values[1]),
                    DEBIT => Err(NOT_FOUND),
                    CASH => {
                        let i = PATHS.iter().position(|&id| id == args[0]).unwrap();
                        let delta = args[1] as i64;
                        if delta != 0 {
                            assert!(delta < 0 && -delta <= values[i]);
                            writes.set(writes.get() + 1);
                        }
                        values[i] += delta;
                        state.set(values);
                        Ok(values[i])
                    }
                    _ => panic!("unexpected native"),
                }
            });
            assert_eq!(bank.transfer(976, -amount), Some(976 - amount));
            assert_eq!(bank.balance(), Some(976 - amount));
            assert_eq!(
                writes.get(),
                if amount > before[0].max(before[1]) {
                    2
                } else {
                    1
                }
            );
        }
    }
}

#[test]
fn transaction_receipt_never_retries_on_refusal_or_error() {
    for result in [Ok(25), Ok(0), Ok(-1), Ok(24), Err(7), Err(8)] {
        let calls = Cell::new(0);
        let bank = Bank(|hash, args: &[u64]| match hash {
            BALANCE => Ok(976), // asynchronous posting
            DEBIT => {
                calls.set(calls.get() + 1);
                assert_eq!(args, [25]);
                result
            }
            _ => panic!("no raw writes after a transaction"),
        });
        assert_eq!(bank.transfer(976, -25), (result == Ok(25)).then_some(951));
        assert_eq!(calls.get(), 1);
    }
}

#[test]
fn reject_stale_total_or_insufficient_funds_before_writing() {
    let bank = Bank(|hash, args: &[u64]| match hash {
        BALANCE => Ok(976),
        DEBIT => Err(NOT_FOUND),
        CASH if args[1] == 0 => Ok(100),
        _ => panic!("unexpected write"),
    });
    for (before, delta) in [
        (976, -100),
        (975, -10),
        (976, -977),
        (976, i64::MIN),
        (976, 0),
    ] {
        assert_eq!(bank.transfer(before, delta), None);
    }
}

#[test]
fn restore_only_verified_legacy_writes() {
    // Refusal, lost reply, external mutation, and failed compensation.
    for (second, restore, remaining) in [
        (276, true, [700, 276]),
        (75, true, [700, 276]),
        (80, true, [700, 80]),
        (276, false, [1, 276]),
    ] {
        let state = Cell::new([700, 276]);
        let bank = Bank(|hash, args: &[u64]| {
            let mut values = state.get();
            match hash {
                BALANCE => Ok(values[0] + values[1]),
                DEBIT => Err(NOT_FOUND),
                CASH => {
                    let i = PATHS.iter().position(|&id| id == args[0]).unwrap();
                    let delta = args[1] as i64;
                    if i == 1 && delta < 0 {
                        assert_eq!(delta, -201);
                        state.set([values[0], second]);
                        return Err(8);
                    }
                    if delta > 0 && !restore {
                        return Err(7);
                    }
                    values[i] += delta;
                    state.set(values);
                    Ok(values[i])
                }
                _ => panic!("unexpected native"),
            }
        });
        assert_eq!(bank.transfer(976, -900), None);
        assert_eq!(state.get(), remaining);
    }
}

#[test]
fn split_balance_is_checked_again_before_debit() {
    // The total was $976 when shown, but the secondary balance has since changed.
    let bank = Bank(|hash, args: &[u64]| match hash {
        BALANCE => Ok(976),
        DEBIT => Err(NOT_FOUND),
        CASH if args == [0x545AA73A, 0] => Ok(700),
        CASH if args == [0x3CC9BCDC, 0] => Ok(275),
        _ => panic!("a mismatched balance must not be debited"),
    });
    assert_eq!(bank.transfer(976, -900), None);
}
