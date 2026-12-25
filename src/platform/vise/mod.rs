//! VISE native plugin. Only the script callback accesses game resources.
//! Table prefixes follow vise.h and GameUI API v1 (ABI 1.x).
mod abi;
mod bank;
mod controller;

mod handset;
pub(crate) mod icon;
mod phone;
mod report;
pub(crate) mod story;
#[cfg(test)]
mod tests;
use crate::{
    app::runtime::{Command, Output, Runtime},
    now,
};

use abi::{text, Host, Info, Ptr, Ui};
use handset::Handset;
use std::{
    ffi::{c_void, CStr},
    mem::size_of,
    sync::Mutex,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
const NAMES: [&CStr; 3] = [
    c"pumpdump_frame_a",
    c"pumpdump_frame_b",
    c"pumpdump_frame_c",
];
const KEYS: [u16; 9] = [
    VK_LEFT, VK_RIGHT, VK_UP, VK_DOWN, VK_RETURN, VK_R, VK_TAB, VK_PRIOR, VK_SPACE,
];

#[derive(Default)]
struct Input {
    held: [bool; 9],
    ignore_until: [u64; 9],
    focused: bool,
    back_since: Option<u64>,
}

impl Input {
    fn sample(&mut self, time: u64, focused: bool, pressed: [bool; 9]) -> Option<u16> {
        // Swallow the tile activation and keys already held on focus changes.
        if !self.focused || !focused {
            self.back_since = None;
            self.focused = focused;
            self.held = pressed;
            self.ignore_until = [time + 100; 9];
            return None;
        }
        // VODKA also maps keyboard Tab to LB. Suppress that mirrored
        // backward action (including a delayed edge) when moving forward.
        if pressed[6] {
            self.ignore_until[7] = time + 75;
        }
        let previous = std::mem::replace(&mut self.held, pressed);
        let back = pressed[5] && !previous[5] && time >= self.ignore_until[5];
        let mut action = None;
        // A single action per tick, with Back taking priority over Select.
        for i in 0..KEYS.len() {
            if pressed[i] && !previous[i] && time >= self.ignore_until[i] {
                // VODKA may report the same keyboard press via PAD a tick later.
                self.ignore_until[i] = time + 75;
                action = Some(KEYS[i]);
            }
        }
        if !pressed[5] {
            self.back_since = None;
            return action;
        }
        if back {
            self.back_since = Some(time);
            return Some(VK_R);
        }
        None
    }

    fn force_close(&self, time: u64) -> bool {
        self.back_since
            .is_some_and(|start| time.saturating_sub(start) >= 1000)
    }
}
struct Plugin {
    host: usize,
    handle: u64,
    runtime: Runtime,
    handset: Handset,
    tile: u32,
    logo: u64,
    input: Input,
    controller: controller::Controller,
    number_keys: [bool; 11],
    running: bool,
    closing: bool,
    release_pending: bool,
    frames: [u64; 3],
    current: usize,
    retry: u64,
    opened: u64,
    generation: Option<u64>,
    next_read: u64,
    next_bank: u64,
    bank_status: Option<Result<bool, Result<i64, u32>>>,
    report: report::Report,
}
const BLOB: &CStr = c"pumpdump.ledger.v1";
struct StoryHost<'a> {
    ui: &'a Ui,
    host: *const c_void,
}
impl crate::platform::vise::story::Backend for StoryHost<'_> {
    fn set(&self, g: u64, data: &[u8]) -> bool {
        self.ui.save_set.is_some_and(|set| unsafe {
            set(
                self.ui.ctx,
                BLOB.as_ptr(),
                g,
                data.as_ptr(),
                data.len() as u32,
            ) == 0
        })
    }
    fn balance(&self) -> Option<i64> {
        self.bank()?.balance()
    }
    fn room(&self) -> Option<i64> {
        self.bank()?.room()
    }
    fn transfer(&self, before: i64, delta: i64) -> Option<i64> {
        self.bank()?.transfer(before, delta)
    }
}

static PLUGIN: Mutex<Option<Plugin>> = Mutex::new(None);
unsafe extern "C" fn tick(_: Ptr, _: f64) {
    let _ = std::panic::catch_unwind(|| {
        if let Ok(mut plugin) = PLUGIN.try_lock() {
            if let Some(p) = plugin.as_mut() {
                if let Some(ui) = Ui::get() {
                    p.tick(&ui)
                } else if p.running {
                    diag!("phone.close ui_unavailable");
                    p.close(None);
                }
            }
        }
    });
}

#[no_mangle]
unsafe extern "C" fn vise_plugin_init(host: *const Host, info: *mut Info) -> i32 {
    std::panic::catch_unwind(|| {
        if host.is_null() || info.is_null() || host.cast::<u32>().read() < 72 {
            return 2;
        }
        let h = &*host;
        if h.major != 1 || h.minor < 1 || h.register.is_none() || h.unregister.is_none() {
            return 2;
        }
        info.write(Info {
            size: size_of::<Info>() as u32,
            major: 1,
            minor: 1,
            name: text("Pump & Dump"),
            version: text(env!("CARGO_PKG_VERSION")),
            author: text("Pump & Dump"),
        });
        let Ok(mut state) = PLUGIN.lock() else {
            return 8;
        };
        if state.is_some() {
            return 4;
        }
        let Some(runtime) = Runtime::start() else {
            return 8;
        };
        let mut handle = 0;
        let status = h.register.unwrap()(h.ctx, tick, std::ptr::null_mut(), &mut handle);
        if status != 0 {
            return status;
        }
        crate::diagnostics::start();
        *state = Some(Plugin {
            host: host as usize,
            handle,
            runtime,
            handset: Default::default(),
            tile: 0,
            logo: 0,
            input: Input::default(),
            controller: controller::Controller::default(),
            number_keys: [false; 11],
            running: false,
            closing: false,
            release_pending: false,
            frames: [0; 3],
            current: 0,
            retry: 0,
            opened: 0,
            generation: None,
            next_read: 0,
            next_bank: 0,
            bank_status: None,
            report: Default::default(),
        });
        0
    })
    .unwrap_or(8)
}
#[no_mangle]
unsafe extern "C" fn vise_plugin_shutdown(host: *const Host) {
    let _ = std::panic::catch_unwind(|| {
        let state = PLUGIN.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(plugin) = state {
            diag!("plugin.shutdown");
            if host as usize == plugin.host {
                if let Some(unregister) = (*host).unregister {
                    unregister((*host).ctx, plugin.handle);
                }
            }
            drop(plugin);
        }
        crate::diagnostics::stop();
    });
}
