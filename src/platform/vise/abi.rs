use std::{
    ffi::{c_char, c_void, CStr},
    mem::{size_of, transmute},
};
use windows_sys::{
    core::w,
    Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress},
};
pub(super) type Ptr = *mut c_void;
pub(super) type Tick = unsafe extern "C" fn(Ptr, f64);
#[repr(C)]
pub(super) struct Host {
    pub(super) size: u32,
    pub(super) major: u16,
    pub(super) minor: u16,
    pub(super) ctx: Ptr,
    pub(super) log: usize,
    pub(super) register: Option<unsafe extern "C" fn(Ptr, Tick, Ptr, *mut u64) -> i32>,
    pub(super) unregister: Option<unsafe extern "C" fn(Ptr, u64) -> i32>,
}
#[repr(C)]
pub(super) struct Text {
    pub(super) p: *const u8,
    pub(super) len: usize,
}
pub(super) fn text(s: &'static str) -> Text {
    Text {
        p: s.as_ptr(),
        len: s.len(),
    }
}
#[repr(C)]
pub(super) struct Info {
    pub(super) size: u32,
    pub(super) major: u16,
    pub(super) minor: u16,
    pub(super) name: Text,
    pub(super) version: Text,
    pub(super) author: Text,
}
#[repr(C)]
pub(super) struct Ui {
    pub(super) size: u32,
    pub(super) version: u32,
    pub(super) available: u32,
    pub(super) reserved: u32,
    pub(super) ctx: Ptr,
    pub(super) first: [usize; 15],
    pub(super) add:
        Option<unsafe extern "C" fn(Ptr, *const c_char, *const c_char, u64, *mut u32) -> i32>,
    pub(super) remove: Option<unsafe extern "C" fn(Ptr, u32) -> i32>,
    pub(super) middle: [usize; 17],
    pub(super) release: Option<unsafe extern "C" fn(Ptr, u64) -> i32>,
    pub(super) pictures: [usize; 4],
    pub(super) open: Option<unsafe extern "C" fn(Ptr, *mut i32) -> i32>,
    pub(super) contacts: [usize; 5],
    pub(super) poll: Option<unsafe extern "C" fn(Ptr, u32, *mut u32) -> i32>,
    pub(super) before_save: [usize; 3],
    pub(super) save_get: Option<
        unsafe extern "C" fn(Ptr, *const c_char, *mut u64, *mut u8, u32, *mut u32, *mut i32) -> i32,
    >,
    pub(super) save_set:
        Option<unsafe extern "C" fn(Ptr, *const c_char, u64, *const u8, u32) -> i32>,
    pub(super) state: [usize; 20],
    pub(super) upload: Option<
        unsafe extern "C" fn(Ptr, *const c_char, u32, u32, *const u8, usize, *mut u64) -> i32,
    >,
    pub(super) grid: [usize; 5],
    pub(super) claim: Option<unsafe extern "C" fn(Ptr, u32, i32, *const c_char) -> i32>,
}
impl Ui {
    pub(super) unsafe fn get() -> Option<Self> {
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
    pub(super) unsafe fn image(&self, name: &CStr, w: u32, h: u32, rgba: &[u8]) -> u64 {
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
