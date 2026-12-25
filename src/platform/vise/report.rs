//! Read-only diagnostics from the VISE host. Nothing here changes game state.
use super::handset::Natives;
use std::ffi::c_void;

const MENU_OPEN: (usize, u16) = (88, 2); // offset in vise_host_api_v1, ABI minor
const READ_LOG: (usize, u16) = (232, 7);
const PLAYER_CONTROL_ON: u64 = 0xBF3072E0CFFAE89E; // natives.1.0.2.1.json

#[repr(C)]
struct Message {
    data: *const u8,
    len: usize,
}
type Line = unsafe extern "C" fn(*mut c_void, u64, u32, Message);
type ReadLog = unsafe extern "C" fn(*mut c_void, u64, Line, *mut c_void, *mut u64) -> u32;
type MenuOpen = unsafe extern "C" fn(*mut c_void, *mut i32) -> u32;

/// Returns the host context and the function, if this VISE has it.
unsafe fn entry<T: Copy>(
    host: *const c_void,
    (offset, minor): (usize, u16),
) -> Option<(*mut c_void, T)> {
    let base = host.cast::<u8>();
    if base.is_null()
        || (base.cast::<u32>().read() as usize) < offset + 8
        || base.add(4).cast::<u16>().read() != 1
        || base.add(6).cast::<u16>().read() < minor
    {
        return None;
    }
    let function = base.add(offset).cast::<Option<T>>().read()?;
    Some((base.add(8).cast::<*mut c_void>().read(), function))
}

// Only fixed labels may leave this module. VISE also stores messages from
// other plugins, potentially including personal paths, balances or tokens.
const EVENTS: &[(&str, &str)] = &[
    (
        "VISE::_ADD_CASH not offered: no image base",
        "missing_image",
    ),
    (
        "VISE::_ADD_CASH not offered: the inventory code could not be read",
        "inventory_unreadable",
    ),
    (
        "VISE::_ADD_CASH not offered: the inventory code's bytes differ",
        "inventory_mismatch",
    ),
    ("VISE::_ADD_CASH ready", "cash_ready"),
    ("VISE::_ADD_CASH not offered", "cash_unavailable"),
    ("VISE::_GET_BANK_BALANCE ready", "total_ready"),
    ("bank sum differs from", "total_mismatch"),
    ("bank transaction prologues differ", "transaction_mismatch"),
    ("VISE::_BANK_ROOM ready", "room_ready"),
    ("VISE::_BANK_CREDIT ready", "credit_ready"),
    ("VISE::_BANK_DEBIT ready", "debit_ready"),
    ("VISE::_ADD_CASH: item write faulted", "cash_write_fault"),
];

unsafe extern "C" fn collect(user: *mut c_void, _: u64, _: u32, message: Message) {
    if user.is_null() || message.data.is_null() || message.len > 4096 {
        return;
    }
    let bytes = std::slice::from_raw_parts(message.data, message.len);
    let Ok(line) = std::str::from_utf8(bytes) else {
        return;
    };
    let flags = &mut *user.cast::<[bool; EVENTS.len()]>();
    for (flag, (pattern, _)) in flags.iter_mut().zip(EVENTS) {
        *flag |= line.contains(pattern);
    }
}

#[derive(Default)]
pub(super) struct Report {
    seq: u64,
    disabled: bool,
    started: bool,
    until: Option<u64>,
    next: u64,
    heartbeat: u64,
    previous: Option<(bool, bool, Option<bool>, Option<bool>)>,
}

impl Report {
    pub(super) unsafe fn host_events(&mut self, host: *const c_void) {
        if self.disabled {
            return;
        }
        let Some((ctx, read)) = entry::<ReadLog>(host, READ_LOG) else {
            self.disabled = true;
            diag!("vise.log unavailable requires_abi=1.7");
            return;
        };
        let mut flags = [false; EVENTS.len()];
        let mut last = self.seq;
        let status = read(
            ctx,
            self.seq,
            collect,
            std::ptr::from_mut(&mut flags).cast(),
            &mut last,
        );
        if status != 0 {
            diag!("vise.log read status={status}");
            self.disabled = true;
            return;
        }
        self.seq = last;
        for (found, (_, label)) in flags.into_iter().zip(EVENTS) {
            if found {
                diag!("vise.log> {label}");
            }
        }
    }

    pub(super) unsafe fn opened(&mut self, host: *const c_void) {
        self.host_events(host);
        self.until = None;
        self.next = 0;
        self.heartbeat = 0;
    }

    pub(super) fn closing(&mut self, now: u64) {
        self.until = Some(now.saturating_add(10_000));
        self.next = 0;
    }

    pub(super) unsafe fn tick(
        &mut self,
        host: *const c_void,
        t: u64,
        running: bool,
        closing: bool,
    ) {
        // One startup sample helps diagnose movement issues before launch.
        let startup = !self.started;
        if startup {
            self.started = true;
            self.host_events(host);
        }
        let final_sample = self.until.is_some_and(|end| t >= end);
        if !startup && !final_sample && (t < self.next || (!running && self.until.is_none())) {
            return;
        }
        if final_sample {
            self.until = None;
        }
        self.next = t + 1000;
        let (menu, player) = controls(host);
        let state = (running, closing, menu, player);
        if self.previous != Some(state) || final_sample || (running && t >= self.heartbeat) {
            self.previous = Some(state);
            self.heartbeat = t + 10_000;
            diag!("controls.state app_open={running} closing={closing} vise_menu={menu:?} player_control={player:?} final={final_sample}");
        }
    }
}

/// (VISE menu open, player control on). `None` means it could not be asked.
pub(super) unsafe fn controls(host: *const c_void) -> (Option<bool>, Option<bool>) {
    let menu = entry::<MenuOpen>(host, MENU_OPEN).and_then(|(ctx, open)| {
        let mut value = 0;
        (open(ctx, &mut value) == 0).then_some(value != 0)
    });
    let player = Natives::from_host(host)
        .and_then(|n| n.value(PLAYER_CONTROL_ON, &[0]))
        .map(|v| v as u8 != 0);
    (menu, player)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_host_and_closed_app_stop_polling() {
        let mut host = [0usize; 9];
        host[0] = 72 | (1 << 32) | (1 << 48);
        let ptr = host.as_ptr().cast();
        let mut r = Report::default();
        unsafe {
            r.tick(ptr, 0, false, false);
            assert!(r.disabled);
            let next = r.next;
            r.tick(ptr, 5000, false, false);
            assert_eq!(r.next, next);
            r.closing(5000);
            r.tick(ptr, 5001, false, true);
            r.tick(ptr, 15000, false, false);
            assert_eq!(r.until, None);
            let final_next = r.next;
            r.tick(ptr, 50000, false, true);
            assert_eq!(r.next, final_next);
        }
    }

    #[test]
    fn empty_host_log_is_not_repolled_every_tick() {
        unsafe extern "C" fn read(
            ctx: *mut c_void,
            _: u64,
            _: Line,
            _: *mut c_void,
            last: *mut u64,
        ) -> u32 {
            *ctx.cast::<usize>() += 1;
            *last = 0;
            0
        }
        let mut count = 0usize;
        let mut host = [0usize; 30];
        host[0] = 240 | (1 << 32) | (7 << 48);
        host[1] = std::ptr::from_mut(&mut count) as usize;
        host[29] = read as *const () as usize;
        let mut r = Report::default();
        for t in 0..200 {
            unsafe {
                r.tick(host.as_ptr().cast(), t, false, false);
            }
        }
        assert_eq!(count, 1);
    }
}
