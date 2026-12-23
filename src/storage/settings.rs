use serde_json::Value;

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Storage::FileSystem::{
    MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
};

const MAX_WALLET_BYTES: u64 = 4 * 1024 * 1024;

pub(crate) fn settings(file: &Path) -> Option<Value> {
    let mut buffer = Vec::new();
    File::open(file)
        .ok()?
        .take(MAX_WALLET_BYTES + 1)
        .read_to_end(&mut buffer)
        .ok()?;
    if buffer.len() as u64 > MAX_WALLET_BYTES {
        return None;
    }
    let bytes = buffer.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&buffer);
    serde_json::from_slice(bytes).ok()
}

pub(crate) fn read_preset(data: &Value, key: &str, count: usize, default: usize) -> usize {
    data.get(key)
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|&value| value < count)
        .unwrap_or(default)
}

fn wide_path(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn failure(stage: &'static str, error: io::Error) -> (&'static str, i32) {
    (stage, error.raw_os_error().unwrap_or_default())
}

pub(crate) fn save_settings(
    path: &Path,
    bid: usize,
    ask: usize,
    sell_sol: usize,
    buy_percent: usize,
    percent_mode: Option<bool>,
) -> Result<(), (&'static str, i32)> {
    let mut temp = path.as_os_str().to_os_string();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    let mut data = serde_json::json!({});
    data["quickBuy"] = Value::from(bid);
    data["quickSell"] = Value::from(ask);
    data["sellSol"] = Value::from(sell_sol);
    data["buyPercent"] = Value::from(buy_percent);
    if let Some(percent) = percent_mode {
        data["percentMode"] = Value::from(percent);
    }
    let bytes = serde_json::to_vec(&data).map_err(|_| ("serialize", 0))?;
    let mut out = File::create(&temp).map_err(|err| failure("open_errno", err))?;
    out.write_all(&bytes)
        .map_err(|err| failure("write_errno", err))?;
    out.flush().map_err(|err| failure("write_errno", err))?;
    drop(out);

    if fs::read(&temp).map_err(|_| ("verify", 0))? != bytes {
        return Err(("verify", 0));
    }
    let from = wide_path(&temp);
    let to = wide_path(path);
    // Both paths remain valid, NUL-terminated UTF-16 strings for the call.
    if unsafe {
        MoveFileExW(
            from.as_ptr(),
            to.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(failure("replace_win32", io::Error::last_os_error()));
    }
    Ok(())
}
