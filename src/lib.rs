#![cfg(windows)]
macro_rules! diag { ($($arg:tt)*) => { crate::diagnostics::event(format!($($arg)*)) } }
mod diagnostics;
mod feed;
mod icon;
mod market;
mod model;
mod view;
pub use feed::*;
pub fn now() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}
fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("PumpDump"))
}
mod handset;
mod phone;
mod runtime;
mod snapshot;
mod story;

#[cfg(feature = "gallery")]
pub mod gallery;
