use super::{invalid, Result};
use p256::ecdsa::{signature::Verifier, Signature, VerifyingKey};
use sha2::{Digest, Sha256};

fn decode<const N: usize>(s: &str) -> Result<[u8; N]> {
    if s.len() != 2 * N || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let mut out = [0; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| invalid())?;
    }
    Ok(out)
}

pub(super) fn matches(bytes: &[u8], expected: &str) -> Result<()> {
    if Sha256::digest(bytes)[..] != decode::<32>(expected)? {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn verify(message: &[u8], signature: &str) -> Result<()> {
    // Windows stores the public point as BCRYPT_ECCKEY_BLOB plus big-endian X and Y.
    let blob = decode::<72>(include_str!("../public-key.hex").trim())?;
    if &blob[..8] != b"ECS1\x20\0\0\0" {
        return Err(invalid());
    }
    let mut point = [4; 65];
    point[1..].copy_from_slice(&blob[8..]);
    let key = VerifyingKey::from_sec1_bytes(&point).map_err(|_| invalid())?;
    let signature = Signature::from_slice(&decode::<64>(signature)?).map_err(|_| invalid())?;
    key.verify(message, &signature).map_err(|_| invalid())
}
