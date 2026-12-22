//! Portable authenticated envelopes for VISE blobs and large snapshots.
//! VISE save blob v1: magic, version, storage kind, SHA-256 of gzip bytes,
//! then the gzip stream for inline saves. External names derive only from the digest.
use crate::domain::Ledger;
use chacha20poly1305::{
    aead::{rand_core::RngCore, Aead, OsRng},
    KeyInit, XChaCha20Poly1305, XNonce,
};

const PORTABLE: &[u8] = b"PDS2";
fn cipher(dir: &Path, create: bool) -> Option<XChaCha20Poly1305> {
    let file = dir.join("wallet.key");
    if create && !file.try_exists().ok()? {
        fs::create_dir_all(dir).ok()?;
        let mut bytes = [0u8; 32];
        OsRng.try_fill_bytes(&mut bytes).ok()?;
        // Never replace a key, including when another process wins publication.
        if !write_once(&file, &bytes) && !file.try_exists().ok()? {
            return None;
        }
    }
    let mut bytes = Vec::new();
    File::open(file)
        .ok()?
        .take(33)
        .read_to_end(&mut bytes)
        .ok()?;
    XChaCha20Poly1305::new_from_slice(&bytes).ok()
}
fn seal(dir: &Path, data: &[u8]) -> Option<Vec<u8>> {
    let mut nonce = [0u8; 24];
    OsRng.try_fill_bytes(&mut nonce).ok()?;
    let encrypted = cipher(dir, true)?
        .encrypt(XNonce::from_slice(&nonce), data)
        .ok()?;
    Some([PORTABLE, &nonce, &encrypted].concat())
}
fn unseal(dir: &Path, data: &[u8]) -> Option<Vec<u8>> {
    if let Some(body) = data.strip_prefix(PORTABLE) {
        let (nonce, encrypted) = body.split_at_checked(24)?;
        return cipher(dir, false)?
            .decrypt(XNonce::from_slice(nonce), encrypted)
            .ok();
    }
    // Read-only compatibility with saves created on Windows in 0.6.0.
    dpapi(data, false)
}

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
    dir.join("snapshots").join(format!("{name}.pds"))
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
    let matches = || {
        bounded(File::open(final_path).ok()?)
            .and_then(|data| unseal(final_path.parent()?.parent()?, &data))
            .filter(|data| data == bytes)
            .map(drop)
    };
    if final_path.try_exists().ok()? {
        return matches();
    }
    let sealed = seal(final_path.parent()?.parent()?, bytes)?;
    fs::create_dir_all(final_path.parent()?).ok()?;
    if write_once(final_path, &sealed) {
        return Some(());
    }
    matches()
}

fn write_once(final_path: &Path, sealed: &[u8]) -> bool {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let temp = final_path.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let Ok(mut file) = File::create_new(&temp) else {
        return false;
    };
    let written = file.write_all(sealed).and_then(|_| file.sync_all());
    drop(file);
    if written.is_ok() {
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let from = wide(&temp);
        let to = wide(final_path);
        // Same directory, no REPLACE_EXISTING. Both buffers are live and NUL-terminated.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } != 0 {
            return true;
        }
    }
    let _ = fs::remove_file(temp);
    false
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
        let sealed = seal(dir, &payload)?;
        if sealed.len() <= MAX_BLOB {
            return Some(sealed);
        }
        payload.truncate(HEADER);
    }
    payload[MAGIC.len()] = EXTERNAL;
    publish(&path(dir, &digest), &compressed)?;
    seal(dir, &payload).filter(|blob| blob.len() <= MAX_BLOB)
}

pub fn decode(dir: &Path, payload: &[u8]) -> Option<Ledger> {
    if payload.len() > MAX_BLOB {
        return None;
    }
    let legacy = !payload.starts_with(PORTABLE);
    let payload = unseal(dir, payload)?;
    if !(HEADER..=MAX_BLOB).contains(&payload.len()) || !payload.starts_with(MAGIC) {
        return None;
    }
    let digest = &payload[MAGIC.len() + 1..HEADER];
    let compressed = match payload[MAGIC.len()] {
        INLINE if payload.len() > HEADER => payload[HEADER..].to_vec(),
        EXTERNAL if payload.len() == HEADER => {
            let mut file = path(dir, digest);
            if legacy {
                file.set_extension("dpapi");
            }
            unseal(dir, &bounded(File::open(file).ok()?)?)?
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
    use crate::domain::Trade;

    #[test]
    fn inline_and_corrupt_blobs() {
        let dir =
            std::env::temp_dir().join(format!("pd-inline-{}-{}", std::process::id(), crate::now()));
        let mut blob = encode(&dir, &Ledger::default()).unwrap();
        assert_eq!(unseal(&dir, &blob).unwrap()[MAGIC.len()], INLINE);
        assert_eq!(decode(&dir, &blob).unwrap().sol, 0.);
        for n in [0, HEADER, blob.len() - 1] {
            assert!(decode(&dir, &blob[..n]).is_none());
        }
        let legacy = dpapi(&unseal(&dir, &blob).unwrap(), true).unwrap();
        assert_eq!(decode(&dir, &legacy).unwrap().sol, 0.);
        let key = dir.join("wallet.key");
        let bytes = fs::read(&key).unwrap();
        fs::remove_file(&key).unwrap();
        assert!(decode(&dir, &blob).is_none() && !key.exists());
        fs::write(&key, [0; 32]).unwrap();
        assert!(decode(&dir, &blob).is_none());
        fs::write(&key, bytes).unwrap();
        blob[HEADER] ^= 1;
        assert!(decode(&dir, &blob).is_none());
        assert!(bounded(std::io::repeat(0)).is_none());
        fs::remove_dir_all(dir).unwrap();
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
        assert_eq!(unseal(&dir, &old).unwrap().len(), HEADER);
        assert_eq!(
            unseal(&dir, &encode(&dir, &wallet).unwrap()),
            unseal(&dir, &old)
        );
        wallet.sol = 5.;
        let new = encode(&dir, &wallet).unwrap();
        assert_ne!(old, new);
        let restored = decode(&dir, &old).unwrap();
        assert_eq!(restored.sol, 0.);
        assert_eq!(restored.history, wallet.history);
        assert_eq!(decode(&dir, &new).unwrap().sol, 5.);
        let file = path(&dir, &unseal(&dir, &new).unwrap()[MAGIC.len() + 1..HEADER]);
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
