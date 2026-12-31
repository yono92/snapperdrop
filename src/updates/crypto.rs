use super::{invalid, Result};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Security::Cryptography::*;

fn decode<const N: usize>(s: &str) -> Result<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return Err(invalid());
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| invalid())?;
    }
    Ok(out)
}

fn digest(bytes: &[u8]) -> Result<[u8; 32]> {
    let mut hash = [0; 32];
    let len = bytes.len().try_into().map_err(|_| invalid())?;
    // SAFETY: The Windows SHA-256 provider writes exactly 32 bytes. No secret or HMAC is used.
    let status = unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, bytes.as_ptr(), len, hash.as_mut_ptr(), 32)
    };
    if status != 0 {
        return Err(invalid());
    }
    Ok(hash)
}

pub(super) fn matches(bytes: &[u8], expected: &str) -> Result<()> {
    if digest(bytes)? != decode::<32>(expected)? {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn verify(message: &[u8], signature: &str) -> Result<()> {
    let blob = decode::<72>(include_str!("public-key.hex").trim())?;
    let sig = decode::<64>(signature)?;
    let hash = digest(message)?;
    let mut key = null_mut();
    // SAFETY: Import only the built-in public key. CNG consumes a SHA-256 digest and
    // fixed-width P-256 signature. All buffers outlive the calls, including on failure.
    unsafe {
        if BCryptImportKeyPair(
            BCRYPT_ECDSA_P256_ALG_HANDLE,
            null_mut(),
            BCRYPT_ECCPUBLIC_BLOB,
            &mut key,
            blob.as_ptr(),
            72,
            0,
        ) != 0
        {
            return Err(invalid());
        }
        let status = BCryptVerifySignature(key, null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0);
        BCryptDestroyKey(key);
        if status != 0 {
            return Err(invalid());
        }
    }
    Ok(())
}
