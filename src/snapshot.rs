//! User-scoped DPAPI protects both VISE blobs and external gzip streams.
//! VISE save blob v1: magic, version, storage kind, SHA-256 of gzip bytes,
//! then the gzip stream for inline saves. External names derive only from the digest.
use crate::model::Ledger;
use flate2::{bufread::GzDecoder, write::GzEncoder, Compression};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};

const MAGIC: &[u8; 5] = b"PDMP\x01";
const INLINE: u8 = 0;
const EXTERNAL: u8 = 1;
const HEADER: usize = MAGIC.len() + 1 + 32;
const MAX_BLOB: usize = 4096;
const LIMIT: usize = 4 * 1024 * 1024;

fn dpapi(input: &[u8], protect: bool) -> Option<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    if input.is_empty() || input.len() > LIMIT {
        return None;
    }
    let source = CRYPT_INTEGER_BLOB {
        cbData: input.len() as u32,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut result = CRYPT_INTEGER_BLOB::default();
    // DPAPI reads the input synchronously and returns a LocalAlloc-owned buffer.
    unsafe {
        let flags = CRYPTPROTECT_UI_FORBIDDEN;
        let ok = if protect {
            CryptProtectData(&source, null(), null(), null(), null(), flags, &mut result)
        } else {
            CryptUnprotectData(
                &source,
                null_mut(),
                null(),
                null(),
                null(),
                flags,
                &mut result,
            )
        };
        if ok == 0 || result.pbData.is_null() {
            return None;
        }
        let len = result.cbData as usize;
        let output = (1..=LIMIT)
            .contains(&len)
            .then(|| std::slice::from_raw_parts(result.pbData, len).to_vec());
        LocalFree(result.pbData.cast());
        output
    }
}

fn path(dir: &Path, digest: &[u8]) -> PathBuf {
    let name: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    dir.join("snapshots").join(format!("{name}.dpapi"))
}

fn bounded(reader: impl Read) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= LIMIT).then_some(bytes)
}

fn publish(final_path: &Path, bytes: &[u8]) -> Option<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let matches = || {
        bounded(File::open(final_path).ok()?)
            .and_then(|data| dpapi(&data, false))
            .filter(|data| data == bytes)
            .map(drop)
    };
    if final_path.try_exists().ok()? {
        return matches();
    }
    let sealed = dpapi(bytes, true)?;
    fs::create_dir_all(final_path.parent()?).ok()?;
    let temp = final_path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::create_new(&temp).ok()?;
    let written = file.write_all(&sealed).and_then(|_| file.sync_all());
    drop(file);
    if written.is_ok() {
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let from = wide(&temp);
        let to = wide(final_path);
        // Same directory, no REPLACE_EXISTING. Both buffers are live and NUL-terminated.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
            return Some(());
        }
    }
    let _ = fs::remove_file(temp);
    // Another writer may have published the same snapshot first.
    matches()
}

pub fn encode(dir: &Path, wallet: &Ledger) -> Option<Vec<u8>> {
    let json = serde_json::to_vec(wallet).ok()?;
    if json.len() > LIMIT {
        return None;
    }
    let mut encoder = GzEncoder::new(Vec::new(), Compression::fast());
    encoder.write_all(&json).ok()?;
    let compressed = encoder.finish().ok()?;
    if compressed.len() > LIMIT {
        return None;
    }
    let digest = Sha256::digest(&compressed);
    let mut payload = MAGIC.to_vec();
    payload.push(INLINE);
    payload.extend_from_slice(&digest);
    if HEADER + compressed.len() <= MAX_BLOB {
        payload.extend_from_slice(&compressed);
        let sealed = dpapi(&payload, true)?;
        if sealed.len() <= MAX_BLOB {
            return Some(sealed);
        }
        payload.truncate(HEADER);
    }
    payload[MAGIC.len()] = EXTERNAL;
    publish(&path(dir, &digest), &compressed)?;
    dpapi(&payload, true).filter(|blob| blob.len() <= MAX_BLOB)
}

pub fn decode(dir: &Path, payload: &[u8]) -> Option<Ledger> {
    if payload.len() > MAX_BLOB {
        return None;
    }
    let payload = dpapi(payload, false)?;
    if !(HEADER..=MAX_BLOB).contains(&payload.len()) || !payload.starts_with(MAGIC) {
        return None;
    }
    let digest = &payload[MAGIC.len() + 1..HEADER];
    let compressed = match payload[MAGIC.len()] {
        INLINE if payload.len() > HEADER => payload[HEADER..].to_vec(),
        EXTERNAL if payload.len() == HEADER => {
            dpapi(&bounded(File::open(path(dir, digest)).ok()?)?, false)?
        }
        _ => return None,
    };
    if &Sha256::digest(&compressed)[..] != digest {
        return None;
    }
    let mut decoder = GzDecoder::new(compressed.as_slice());
    let json = bounded(&mut decoder)?;
    if !decoder.into_inner().is_empty() {
        return None;
    }
    Ledger::from_json(&serde_json::from_slice(&json).ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Trade;

    #[test]
    fn inline_and_corrupt_blobs() {
        let dir = std::env::temp_dir();
        let mut blob = encode(&dir, &Ledger::default()).unwrap();
        assert_eq!(dpapi(&blob, false).unwrap()[MAGIC.len()], INLINE);
        assert_eq!(decode(&dir, &blob).unwrap().sol, 0.);
        for n in [0, HEADER, blob.len() - 1] {
            assert!(decode(&dir, &blob[..n]).is_none());
        }
        blob[HEADER] ^= 1;
        assert!(decode(&dir, &blob).is_none());
        assert!(bounded(std::io::repeat(0)).is_none());
    }

    #[test]
    fn full_history_immutable_snapshots_and_missing_file() {
        let dir = std::env::temp_dir().join(format!(
            "pd-snapshot-{}-{}",
            std::process::id(),
            crate::now()
        ));
        fs::create_dir(&dir).unwrap();
        let mut wallet = Ledger::default();
        for n in 0..500 {
            wallet.history.push(Trade {
                mint: format!("{:x}", Sha256::digest(n.to_string())),
                symbol: "TOKEN".into(),
                buy: true,
                sol: 0.1,
                units: 10.,
                pnl_sol: 0.,
                time: n,
            });
        }
        let old = encode(&dir, &wallet).unwrap();
        assert_eq!(dpapi(&old, false).unwrap().len(), HEADER);
        assert_eq!(
            dpapi(&encode(&dir, &wallet).unwrap(), false),
            dpapi(&old, false)
        );
        wallet.sol = 5.;
        let new = encode(&dir, &wallet).unwrap();
        assert_ne!(old, new);
        let restored = decode(&dir, &old).unwrap();
        assert_eq!(restored.sol, 0.);
        assert_eq!(restored.history, wallet.history);
        assert_eq!(decode(&dir, &new).unwrap().sol, 5.);
        let file = path(&dir, &dpapi(&new, false).unwrap()[MAGIC.len() + 1..HEADER]);
        fs::write(&file, b"broken").unwrap();
        assert!(decode(&dir, &new).is_none());
        assert!(encode(&dir, &wallet).is_none());
        assert_eq!(fs::read(&file).unwrap(), b"broken");
        fs::remove_file(file).unwrap();
        assert!(decode(&dir, &new).is_none());
        assert!(decode(&dir, &old).is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
