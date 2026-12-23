// Standalone black-box driver; links no Pump & Dump code.
use std::{
    ffi::CStr,
    mem::transmute,
    sync::atomic::{AtomicUsize, Ordering::*},
};
#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(path: *const u16) -> usize;
    fn GetProcAddress(module: usize, name: *const u8) -> usize;
}
unsafe fn load(path: &str) -> usize {
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .encode_utf16()
        .chain([0])
        .collect::<Vec<_>>();
    let h = LoadLibraryW(path.as_ptr());
    assert_ne!(h, 0, "{}", std::io::Error::last_os_error());
    h
}
static TICK: AtomicUsize = AtomicUsize::new(0);
static FRAME: AtomicUsize = AtomicUsize::new(0);
static TARGET: AtomicUsize = AtomicUsize::new(5);
static CLAIM: AtomicUsize = AtomicUsize::new(0);
static DRAWS: AtomicUsize = AtomicUsize::new(0);
static UPLOADS: AtomicUsize = AtomicUsize::new(0);
static SAVE: std::sync::Mutex<Vec<u8>> = std::sync::Mutex::new(Vec::new());
static BANK: AtomicUsize = AtomicUsize::new(1_000);
static SAVE_READS: AtomicUsize = AtomicUsize::new(0);
static BANK_READS: AtomicUsize = AtomicUsize::new(0);
const GENERATION: u64 = 1;
unsafe extern "C" fn save_get(
    _: usize,
    name: *const i8,
    generation: *mut u64,
    out: *mut u8,
    capacity: u32,
    len: *mut u32,
    present: *mut i32,
) -> i32 {
    assert_eq!(CStr::from_ptr(name), c"pumpdump.ledger.v1");
    let bytes = SAVE.lock().unwrap();
    SAVE_READS.fetch_add(1, SeqCst);
    *generation = GENERATION;
    *len = bytes.len() as u32;
    *present = (!bytes.is_empty()) as i32;
    if capacity < *len {
        return 2;
    }
    if !bytes.is_empty() {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
    }
    0
}
unsafe extern "C" fn save_set(
    _: usize,
    name: *const i8,
    generation: u64,
    data: *const u8,
    len: u32,
) -> i32 {
    assert_eq!(CStr::from_ptr(name), c"pumpdump.ledger.v1");
    if generation != GENERATION || len > 4096 {
        return 2;
    }
    let mut bytes = SAVE.lock().unwrap();
    bytes.clear();
    if len != 0 {
        bytes.extend_from_slice(std::slice::from_raw_parts(data, len as usize));
    }
    0
}
unsafe extern "C" fn reg(_: usize, t: usize, _: usize, out: *mut u64) -> i32 {
    TICK.store(t, SeqCst);
    *out = 1;
    0
}
extern "C" fn unreg(_: usize, _: u64) -> i32 {
    TICK.store(0, SeqCst);
    0
}
unsafe extern "C" fn add(_: usize, _: *const u8, label: *const i8, key: u64, id: *mut u32) -> i32 {
    assert_eq!(CStr::from_ptr(label).to_bytes(), b"Pump & Dump");
    assert_eq!(key, 88);
    *id = 67;
    7
}
unsafe extern "C" fn open(_: usize, out: *mut i32) -> i32 {
    *out = (!matches!(FRAME.load(SeqCst), 225..280)) as i32;
    0
}
unsafe extern "C" fn poll(_: usize, id: u32, out: *mut u32) -> i32 {
    *out = if matches!(FRAME.load(SeqCst), 2 | 280) {
        id
    } else {
        0
    };
    0
}
unsafe extern "C" fn upload(
    _: usize,
    _: *const u8,
    w: u32,
    h: u32,
    px: *const u8,
    len: usize,
    key: *mut u64,
) -> i32 {
    assert_eq!(len, (w * h * 4) as usize);
    let rgba = std::slice::from_raw_parts(px, len);
    assert!(rgba.iter().any(|b| *b != 0));
    if w == 64 {
        assert_eq!(h, 64);
        *key = 88;
    } else {
        assert_eq!((w, h), (360, 720));
        *key = 99;
        UPLOADS.fetch_add(1, SeqCst);
    }
    0
}
extern "C" fn release(_: usize, _: u64) -> i32 {
    0
}
extern "C" fn claim(_: usize, tile: u32, active: i32, _: *const i8) -> i32 {
    assert_eq!(tile, 67);
    CLAIM.store(active as usize, SeqCst);
    0
}
unsafe extern "C" fn invoke(_: usize, h: u64, call: *mut u64) -> i32 {
    let args = call.add(2);
    let out = call.add(34);
    *call.add(1) = 4;
    *out = match h {
        // VISE returns the amount credited, but the new balance on debit.
        0x5649534542414E4B => {
            BANK_READS.fetch_add(1, SeqCst);
            BANK.load(SeqCst) as u64
        }
        0x56495345424B524D => 999_999_999 - BANK.load(SeqCst) as u64,
        0x56495345424B4352 => {
            let credit = (*args as usize).min(999_999_999 - BANK.load(SeqCst));
            BANK.fetch_add(credit, SeqCst);
            credit as u64
        }
        0x5649534543415331 => {
            assert_eq!(*args, 0x545AA73A);
            let before = BANK.load(SeqCst);
            let after = before
                .checked_add_signed(*args.add(1) as isize)
                .unwrap_or(before);
            BANK.store(after, SeqCst);
            after as u64
        }
        0x6471F11FF69D8A77 => 1,
        0x562E4C2A72A20A2F => 2,
        0xC9C4698B309482AE | 0x6DEF2C9A2589560C => 8,
        0xD1F0E9882BD42914 => 1,
        0x1C97BB4B57671734 => 6,
        // Simulate a visible swap with stale HUD readback for the whole session.
        0x05DB53CE80F94EE6 => 5,
        0x8322B5196D98C143 => {
            TARGET.store(*args.add(3) as usize, SeqCst);
            1
        }
        0x030EFF3E882056A7 => FRAME.load(SeqCst) as u64,
        0x9F47B86CD5A28148 => {
            DRAWS.fetch_add(1, SeqCst);
            0
        }
        _ => 0,
    };
    0
}
fn main() {
    unsafe {
        let path = std::env::args().nth(1).unwrap();
        let dir = std::env::current_dir().unwrap().join(format!(
            "case-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        std::env::set_var("LOCALAPPDATA", &dir);
        let core = load("vise_core.dll");
        let set: unsafe extern "C" fn(*const usize) =
            transmute(GetProcAddress(core, b"install_fixture\0".as_ptr()));
        let mut ui = [0usize; 81];
        ui[0] = 648 | (1 << 32);
        ui[1] = 1;
        ui[2] = 1;
        ui[18] = add as *const () as usize;
        ui[37] = release as *const () as usize;
        ui[42] = open as *const () as usize;
        ui[48] = poll as *const () as usize;
        ui[52] = save_get as *const () as usize;
        ui[53] = save_set as *const () as usize;
        ui[74] = upload as *const () as usize;
        ui[80] = claim as *const () as usize;
        set(ui.as_ptr());
        let dll = load(&path);
        let init: unsafe extern "C" fn(*const usize, *mut usize) -> i32 =
            transmute(GetProcAddress(dll, b"vise_plugin_init\0".as_ptr()));
        let stop: unsafe extern "C" fn(*const usize) =
            transmute(GetProcAddress(dll, b"vise_plugin_shutdown\0".as_ptr()));
        let mut host = [0usize; 9];
        host[0] = 72 | (1 << 32) | (10 << 48);
        host[3] = reg as *const () as usize;
        host[4] = unreg as *const () as usize;
        host[8] = invoke as *const () as usize;
        let mut info = [0usize; 7];
        assert_eq!(init(host.as_ptr(), info.as_mut_ptr()), 0);
        let tick: unsafe extern "C" fn(usize, f64) = transmute(TICK.load(SeqCst));
        for i in 0..390 {
            FRAME.store(i, SeqCst);
            // Lose GameUI during the second visit with the phone still open.
            if i == 325 || i == 330 {
                ui[1] = usize::from(i == 330);
                set(ui.as_ptr());
            }
            tick(0, 0.016);
            std::thread::sleep(std::time::Duration::from_millis(16));
            if i == 215 || i == 320 {
                assert_eq!(CLAIM.load(SeqCst), 1);
                assert_eq!(TARGET.load(SeqCst), 6);
            }
        }
        assert_eq!(CLAIM.load(SeqCst), 0);
        assert_eq!(TARGET.load(SeqCst), 5);
        assert!(DRAWS.load(SeqCst) > 3);
        assert!(SAVE_READS.load(SeqCst) > 0, "missing story lookup");
        assert!(BANK_READS.load(SeqCst) > 0, "missing BuckMe lookup");
        assert_eq!(BANK.load(SeqCst), 1_000, "unexpected transfer");
        stop(host.as_ptr());
        assert_eq!(TICK.load(SeqCst), 0);
        let log = dir.join("PumpDump/PumpDump.log");
        let text = std::fs::read_to_string(log).unwrap();
        assert!(text.contains("session.start") && text.contains("paint.summary"));
        println!(
            "PASS {path}: tile, {} uploads, {} draws, reopen, GameUI recovery, stock screen restored, log mode checked",
            UPLOADS.load(SeqCst),
            DRAWS.load(SeqCst)
        );
    }
}
