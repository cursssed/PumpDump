#![cfg(windows)]
macro_rules! diag { ($($arg:tt)*) => { crate::diagnostics::event(format!($($arg)*)) } }

mod app;
mod diagnostics;
mod domain;
mod network;
mod platform;
mod providers;
mod storage;
mod ui;

// Preserve the public surface used by external hosts.
pub use app::feed::{Feed, Listing};
pub use domain::{Coin, Order};
pub use network::{worker, Shared};
pub fn now() -> u64 {
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }
}
fn data_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.join("PumpDump"))
}

#[cfg(feature = "gallery")]
pub mod gallery;
