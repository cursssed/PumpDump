//! VISE native plugin. Only the script callback accesses game resources.
//! Table prefixes follow vise.h and GameUI API v1 (ABI 1.x).
use crate::{
    handset::Handset,
    icon, now,
    runtime::{Command, Output, Runtime},
};
use std::{
    ffi::{c_char, c_void, CStr},
    mem::{size_of, transmute},
    sync::Mutex,
};
use windows_sys::{
    core::w,
    Win32::{
        System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
        UI::Input::KeyboardAndMouse::*,
    },
};
type Ptr = *mut c_void;
type Tick = unsafe extern "C" fn(Ptr, f64);
#[repr(C)]
struct Host {
    size: u32,
    major: u16,
    minor: u16,
    ctx: Ptr,
    log: usize,
    register: Option<unsafe extern "C" fn(Ptr, Tick, Ptr, *mut u64) -> i32>,
    unregister: Option<unsafe extern "C" fn(Ptr, u64) -> i32>,
}
#[repr(C)]
struct Text {
    p: *const u8,
    len: usize,
}
fn text(s: &'static str) -> Text {
    Text {
        p: s.as_ptr(),
        len: s.len(),
    }
}
#[repr(C)]
struct Info {
    size: u32,
    major: u16,
    minor: u16,
    name: Text,
    version: Text,
    author: Text,
}
#[repr(C)]
struct Ui {
    size: u32,
    version: u32,
    available: u32,
    reserved: u32,
    ctx: Ptr,
    first: [usize; 15],
    add: Option<unsafe extern "C" fn(Ptr, *const c_char, *const c_char, u64, *mut u32) -> i32>,
    remove: Option<unsafe extern "C" fn(Ptr, u32) -> i32>,
    middle: [usize; 17],
    release: Option<unsafe extern "C" fn(Ptr, u64) -> i32>,
    pictures: [usize; 4],
    open: Option<unsafe extern "C" fn(Ptr, *mut i32) -> i32>,
    contacts: [usize; 5],
    poll: Option<unsafe extern "C" fn(Ptr, u32, *mut u32) -> i32>,
    before_save: [usize; 3],
    save_get: Option<
        unsafe extern "C" fn(Ptr, *const c_char, *mut u64, *mut u8, u32, *mut u32, *mut i32) -> i32,
    >,
    save_set: Option<unsafe extern "C" fn(Ptr, *const c_char, u64, *const u8, u32) -> i32>,
    state: [usize; 20],
    upload: Option<
        unsafe extern "C" fn(Ptr, *const c_char, u32, u32, *const u8, usize, *mut u64) -> i32,
    >,
    grid: [usize; 5],
    claim: Option<unsafe extern "C" fn(Ptr, u32, i32, *const c_char) -> i32>,
}
impl Ui {
    unsafe fn get() -> Option<Self> {
        let module = GetModuleHandleW(w!("vise_core.dll"));
        if module.is_null() {
            return None;
        }
        let f: unsafe extern "C" fn(*mut Self, u32) -> i32 = transmute(GetProcAddress(
            module,
            c"vise_core_get_gameui_api".as_ptr().cast(),
        )?);
        let mut ui: Self = std::mem::zeroed();
        if f(&mut ui, size_of::<Self>() as u32) == 0
            || ui.version != 1
            || ui.available == 0
            || ui.ctx.is_null()
            || ui.size < size_of::<Self>() as u32
        {
            return None;
        }
        ui.add?;
        ui.release?;
        ui.open?;
        ui.poll?;
        ui.upload?;
        Some(ui)
    }
    unsafe fn image(&self, name: &CStr, w: u32, h: u32, rgba: &[u8]) -> u64 {
        if rgba.len() != w as usize * h as usize * 4 {
            return 0;
        }
        let mut key = 0;
        if self.upload.unwrap()(
            self.ctx,
            name.as_ptr(),
            w,
            h,
            rgba.as_ptr(),
            rgba.len(),
            &mut key,
        ) != 0
        {
            return 0;
        }
        key
    }
}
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
}

impl Input {
    fn sample(&mut self, time: u64, focused: bool, pressed: [bool; 9]) -> Option<u16> {
        // Swallow the tile activation and keys already held on focus changes.
        if !self.focused || !focused {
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
        let mut action = None;
        // A single action per tick, with Back taking priority over Select.
        for i in 0..KEYS.len() {
            if pressed[i] && !previous[i] && time >= self.ignore_until[i] {
                // VODKA may report the same keyboard press via PAD a tick later.
                self.ignore_until[i] = time + 75;
                action = Some(KEYS[i]);
            }
        }
        action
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
    number_keys: [bool; 11],
    running: bool,
    closing: bool,
    frames: [u64; 3],
    current: usize,
    retry: u64,
    opened: u64,
    generation: Option<u64>,
    next_read: u64,
    next_bank: u64,
}
const BLOB: &CStr = c"pumpdump.ledger.v1";
struct StoryHost<'a> {
    ui: &'a Ui,
    host: *const c_void,
}
impl StoryHost<'_> {
    fn native(&self, hash: u64, args: &[u64]) -> Option<i64> {
        let n = unsafe { crate::handset::Natives::from_host(self.host) }?;
        let v = n.value(hash, args)? as i64;
        (0..=crate::story::MAX_BANK).contains(&v).then_some(v)
    }
}
impl crate::story::Backend for StoryHost<'_> {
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
        self.native(0x5649534542414E4B, &[0])
    }
    fn room(&self) -> Option<i64> {
        self.native(0x56495345424B524D, &[])
    }
    fn transfer(&self, delta: i64) -> Option<i64> {
        if delta > 0 {
            self.native(0x56495345424B4352, &[delta as u64])
        } else {
            // The debit native acts on one bank item. Refuse a split balance.
            let bucket = self.native(0x5649534543415331, &[0x545AA73A, 0])?;
            if self.balance() != Some(bucket) || bucket < -delta {
                return None;
            }
            self.native(0x5649534543415331, &[0x545AA73A, delta as u64])
        }
    }
}
impl Plugin {
    // Register the name before the first load, even if the phone has never opened.
    unsafe fn story(&mut self, ui: &Ui, open: bool) {
        use crate::story::{self, Backend};
        let t = now();
        if !open && t < self.next_read {
            return;
        }
        self.next_read = t + 500;
        let mut bytes = [0u8; 4096];
        let (mut gen, mut len, mut present) = (0, 0, -1);
        let valid = ui.save_get.is_some_and(|get| {
            get(
                ui.ctx,
                BLOB.as_ptr(),
                &mut gen,
                bytes.as_mut_ptr(),
                4096,
                &mut len,
                &mut present,
            ) == 0
        }) && len <= 4096
            && ((present == 0 && len == 0) || (present == 1 && len > 0));
        let current = valid.then_some(gen);
        if current != self.generation {
            self.generation = current;
            self.next_bank = 0;
            let _ = self.runtime.tx.send(Command::Story(
                current.map(|g| (g, bytes[..len as usize].to_vec())),
            ));
            *self.runtime.slot.lock().unwrap() = None;
        }
        let host = StoryHost {
            ui,
            host: self.host as *const c_void,
        };
        self.runtime.bridge.process(|job| {
            if !valid || !open || !self.running {
                return story::Outcome::Rejected;
            }
            story::apply(&host, job, gen, &bytes[..len as usize])
        });
        if open && (t >= self.next_bank || !self.running) {
            self.next_bank = t + 1000;
            let _ = self.runtime.tx.send(Command::Bank(host.balance()));
        }
    }
    unsafe fn close(&mut self, ui: &Ui) {
        self.running = false;
        self.closing = true;
        let _ = self.runtime.tx.send(Command::Close);
        if let Some(claim) = ui.claim {
            claim(ui.ctx, self.tile, 0, c"Pump & Dump".as_ptr());
        }
    }
    unsafe fn tick(&mut self, ui: &Ui) {
        let host = self.host as *const c_void;
        if self.tile == 0 {
            self.story(ui, false);
            if now() < self.retry {
                return;
            }
            self.retry = now() + 2000;
            if self.logo == 0 {
                self.logo = ui.image(c"pumpdump_icon", 64, 64, &icon::rgba());
            }
            if self.logo == 0 {
                diag!("phone.icon unavailable");
                return;
            }
            let mut id = 0;
            let code = ui.add.unwrap()(
                ui.ctx,
                c"pumpdump".as_ptr(),
                c"Pump & Dump".as_ptr(),
                self.logo,
                &mut id,
            );
            diag!("phone.tile status={code} id={id}");
            if code == 0 || code == 7 {
                self.tile = id
            }
            return;
        }
        let mut launch = 0;
        ui.poll.unwrap()(ui.ctx, self.tile, &mut launch);
        if !self.running && launch == 0 {
            self.story(ui, false);
        }
        if self.closing {
            if self.handset.close(host) {
                self.closing = false;
                for id in &mut self.frames {
                    if *id != 0 && ui.release.unwrap()(ui.ctx, *id) == 0 {
                        *id = 0;
                    }
                }
            }
            return;
        }
        if !self.running && launch == 0 {
            return;
        }
        let mut open = 0;
        if ui.open.unwrap()(ui.ctx, &mut open) != 0 || open == 0 {
            if self.running {
                self.close(ui)
            }
            return;
        }
        self.story(ui, true);
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetForegroundWindow, GetWindowThreadProcessId,
        };
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let foreground = pid == std::process::id();
        let mut pressed = [false; 9];
        if foreground {
            pressed = Handset::controls(host);
            for (i, key) in KEYS.iter().take(7).enumerate() {
                pressed[i] |= GetAsyncKeyState(*key as i32) < 0;
            }
            pressed[4] |= GetAsyncKeyState(VK_SHIFT as i32) < 0;
            pressed[8] |= GetAsyncKeyState(VK_SPACE as i32) < 0;
        }
        if !self.running {
            self.input = Input::default();
            self.running = true;
            self.opened = now();
            self.current = 0;
            *self.runtime.slot.lock().unwrap() = None;
            if let Some(claim) = ui.claim {
                claim(ui.ctx, self.tile, 1, c"Pump & Dump".as_ptr());
            }
            let _ = self.runtime.tx.send(Command::Open);
        }
        let editing = self
            .runtime
            .editing
            .load(std::sync::atomic::Ordering::Relaxed);
        let numbers = std::array::from_fn::<_, 11, _>(|i| {
            foreground
                && editing
                && if i == 10 {
                    GetAsyncKeyState(VK_BACK as i32) < 0
                } else {
                    GetAsyncKeyState(VK_0 as i32 + i as i32) < 0
                        || GetAsyncKeyState(VK_NUMPAD0 as i32 + i as i32) < 0
                }
        });
        let digit = if self.input.focused && foreground {
            numbers
                .iter()
                .enumerate()
                .find(|(i, on)| **on && !self.number_keys[*i])
                .map(|(i, _)| if i == 10 { VK_BACK } else { VK_0 + i as u16 })
        } else {
            None
        };
        self.number_keys = numbers;
        if let Some(key) = self.input.sample(now(), foreground, pressed).or(digit) {
            let _ = self.runtime.tx.send(Command::Key(key));
        }
        let output = self.runtime.slot.lock().unwrap().take();
        match output {
            Some(Output::Exit) => {
                self.close(ui);
                return;
            }
            Some(Output::Frame(bytes)) => {
                let next = (self.current + 1) % 3;
                let started = std::time::Instant::now();
                let key = ui.image(NAMES[next], 360, 720, &bytes);
                diag!(
                    "phone.upload ok={} ms={:.2}",
                    (key != 0) as u8,
                    started.elapsed().as_secs_f64() * 1000.
                );
                if key != 0 {
                    self.frames[next] = key;
                    self.current = next;
                }
            }
            _ => {}
        }
        let key = self.frames[self.current];
        if (key == 0 && now() - self.opened > 4000)
            || !self
                .handset
                .draw(host, key, NAMES[self.current].to_str().unwrap())
        {
            self.close(ui);
        }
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
                    p.running = false;
                    p.closing = true;
                    let _ = p.runtime.tx.send(Command::Close);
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
            number_keys: [false; 11],
            running: false,
            closing: false,
            frames: [0; 3],
            current: 0,
            retry: 0,
            opened: 0,
            generation: None,
            next_read: 0,
            next_bank: 0,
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn input_edges_ignore_activation_and_delayed_duplicates() {
        let mut input = Input::default();
        let mut keys = [false; 9];
        keys[4] = true;
        assert_eq!(input.sample(0, true, keys), None);
        assert_eq!(input.sample(500, true, keys), None);
        input.sample(520, true, [false; 9]);
        assert_eq!(input.sample(550, true, keys), Some(VK_RETURN));
        input.sample(570, true, [false; 9]);
        assert_eq!(input.sample(590, true, keys), None);
        keys[5] = true;
        assert_eq!(input.sample(690, true, keys), Some(VK_R));
        input.sample(700, false, [false; 9]);
        assert_eq!(input.sample(850, true, keys), None);
    }
    #[test]
    fn shoulder_buttons_and_mirrored_tab() {
        let mut input = Input::default();
        let mut keys = [false; 9];
        input.sample(0, true, keys);
        keys[6] = true;
        keys[7] = true;
        assert_eq!(input.sample(200, true, keys), Some(VK_TAB));
        keys[6] = false;
        keys[7] = false;
        input.sample(220, true, keys);
        keys[7] = true;
        assert_eq!(input.sample(240, true, keys), None);
        keys[7] = false;
        input.sample(260, true, keys);
        keys[7] = true;
        assert_eq!(input.sample(400, true, keys), Some(VK_PRIOR));
        keys[7] = false;
        keys[6] = true;
        assert_eq!(input.sample(600, true, keys), Some(VK_TAB));
        assert_eq!(input.sample(750, true, keys), None);
    }
    #[test]
    fn layout() {
        assert_eq!(std::mem::offset_of!(Ui, add), 144);
        assert_eq!(std::mem::offset_of!(Ui, poll), 384);
        assert_eq!(std::mem::offset_of!(Ui, save_get), 416);
        assert_eq!(std::mem::offset_of!(Ui, save_set), 424);
        assert_eq!(std::mem::offset_of!(Ui, upload), 592);
        assert_eq!(std::mem::offset_of!(Ui, claim), 640);
        assert_eq!(size_of::<Info>(), 56);
        assert_eq!(size_of::<Host>(), 40);
        assert_eq!(icon::rgba().len(), 64 * 64 * 4);
    }
}
