//! Reuse the existing non-exportable CNG key and verify its output against the app's public pin.
use super::{invalid, Result};
use sha2::{Digest, Sha256};
use windows_sys::{core::w, Win32::Security::Cryptography::*};

#[derive(Default)]
struct Handle(NCRYPT_HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        if self.0 != 0 {
            // SAFETY: the provider and key handles are owned by separate local guards.
            unsafe {
                NCryptFreeObject(self.0);
            }
        }
    }
}

struct SigningKey {
    key: Handle,
    _provider: Handle,
}

impl SigningKey {
    fn load(initialize: bool) -> Result<Self> {
        let mut provider = Handle::default();
        let mut key = Handle::default();
        let name = w!("SnapperDrop.Windows.Update.v1");
        // SAFETY: the provider and key handles have one owner each. No overwrite flag is used.
        let status = unsafe {
            if NCryptOpenStorageProvider(&mut provider.0, MS_KEY_STORAGE_PROVIDER, 0) != 0 {
                return Err(invalid());
            }
            NCryptOpenKey(provider.0, &mut key.0, name, 0, NCRYPT_SILENT_FLAG)
        };
        if status == windows_sys::Win32::Foundation::NTE_BAD_KEYSET && initialize {
            key = create(&provider, Some(name))?;
        } else if status != 0 {
            return Err(std::io::Error::other("Use the original release account and existing CNG key"));
        }
        Ok(Self { key, _provider: provider })
    }

    fn open() -> Result<Self> {
        let key = Self::load(false)?;
        if key.public()? != include_str!("../../src/updates/public-key.hex").trim() {
            return Err(std::io::Error::other("Key does not match the application update public key"));
        }
        Ok(key)
    }

    fn public(&self) -> Result<String> {
        let mut public = [0u8; 72];
        let mut size = 0;
        // SAFETY: export only the public coordinates into a fixed-size buffer.
        let status = unsafe {
            NCryptExportKey(
                self.key.0,
                0,
                BCRYPT_ECCPUBLIC_BLOB,
                std::ptr::null(),
                public.as_mut_ptr(),
                72,
                &mut size,
                NCRYPT_SILENT_FLAG,
            )
        };
        if status != 0 || size != 72 {
            return Err(invalid());
        }
        Ok(hex(&public))
    }
}

fn create(provider: &Handle, name: Option<windows_sys::core::PCWSTR>) -> Result<Handle> {
    let mut key = Handle::default();
    // SAFETY: the provider lives through finalization. The optional name is a static wide string.
    // No name means an ephemeral test key. The provider rejects overwriting any existing key.
    unsafe {
        if NCryptCreatePersistedKey(
            provider.0,
            &mut key.0,
            NCRYPT_ECDSA_P256_ALGORITHM,
            name.unwrap_or(std::ptr::null()),
            0,
            0,
        ) != 0
        {
            return Err(invalid());
        }
        for (property, value) in
            [(NCRYPT_KEY_USAGE_PROPERTY, NCRYPT_ALLOW_SIGNING_FLAG), (NCRYPT_EXPORT_POLICY_PROPERTY, 0)]
        {
            if NCryptSetProperty(key.0, property, value.to_ne_bytes().as_ptr(), 4, 0) != 0 {
                return Err(invalid());
            }
        }
        if NCryptFinalizeKey(key.0, 0) != 0 {
            return Err(invalid());
        }
    }
    Ok(key)
}

pub(super) fn initialize() -> Result<()> {
    use std::{io::Write, path::Path};
    let path = Path::new("src/updates/public-key.hex");
    if path.try_exists()? {
        return check_key();
    }
    // Only an explicit bootstrap in an unpinned source tree may create a key.
    super::pack::target_directory()?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().ok_or_else(invalid)?)?;
    let key = SigningKey::load(true)?;
    writeln!(file, "{}", key.public()?)?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    println!("Public key initialized. Rebuild the application and release tool.");
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) fn check_key() -> Result<()> {
    SigningKey::open()?;
    println!("The CNG public key matches the pinned update key.");
    Ok(())
}

pub(super) fn signature(message: &[u8]) -> Result<String> {
    let signing = SigningKey::open()?;
    Ok(hex(&sign(&signing.key, message)?))
}

fn sign(key: &Handle, message: &[u8]) -> Result<[u8; 64]> {
    let hash = Sha256::digest(message);
    let mut bytes = [0u8; 64];
    let mut len = 0;
    // SAFETY: fixed-width digest and P-256 signature buffers live through NCryptSignHash.
    unsafe {
        if NCryptSignHash(
            key.0,
            std::ptr::null(),
            hash.as_ptr(),
            32,
            bytes.as_mut_ptr(),
            64,
            &mut len,
            NCRYPT_SILENT_FLAG,
        ) != 0
            || len != 64
        {
            return Err(invalid());
        }
    }
    Ok(bytes)
}

#[test]
fn signs_with_an_unnamed_ephemeral_key_only() {
    let mut provider = Handle::default();
    // SAFETY: this test never opens a named key and holds the provider until the test ends.
    assert_eq!(unsafe { NCryptOpenStorageProvider(&mut provider.0, MS_KEY_STORAGE_PROVIDER, 0) }, 0);
    let key = create(&provider, None).unwrap();
    let msg = b"SnapperDrop local signing test";
    let sig = sign(&key, msg).unwrap();
    let verify = |body: &[u8]| {
        let hash = Sha256::digest(body);
        // SAFETY: the digest, signature and ephemeral key remain live during verification.
        unsafe { NCryptVerifySignature(key.0, std::ptr::null(), hash.as_ptr(), 32, sig.as_ptr(), 64, 0) == 0 }
    };
    assert!(verify(msg));
    assert!(!verify(b"different"));
}
