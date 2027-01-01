//! The private certificate key remains in the user's Windows key provider.
use super::{invalid, resources::wide, run, Result};
use std::{ffi::OsStr, io, path::Path, process::Command, ptr::null_mut};
use windows_sys::Win32::Security::{
    Cryptography::{CertGetCertificateContextProperty, CERT_SHA1_HASH_PROP_ID},
    WinTrust::*,
};

pub(super) struct Signer {
    thumbprint: String,
    timestamp: String,
}

impl Signer {
    pub(super) fn new(pin: &OsStr, service: &OsStr) -> Result<Self> {
        let pin = pin.to_str().ok_or_else(invalid)?;
        let url = url::Url::parse(service.to_str().ok_or_else(invalid)?).map_err(|_| invalid())?;
        if pin.len() != 40
            || !pin.bytes().all(|b| b.is_ascii_hexdigit())
            || !matches!(url.scheme(), "http" | "https")
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err(io::Error::other("Use a certificate thumbprint and a public HTTP(S) timestamp URL"));
        }
        Ok(Self { thumbprint: pin.to_ascii_lowercase(), timestamp: url.to_string() })
    }

    pub(super) fn sign(&self, exe: &Path) -> Result<()> {
        run(Command::new("signtool.exe")
            .args([
                "sign",
                "/s",
                "My",
                "/sha1",
                &self.thumbprint,
                "/fd",
                "SHA256",
                "/tr",
                &self.timestamp,
                "/td",
                "SHA256",
            ])
            .arg(exe))?;
        self.verify(exe)
    }

    pub(super) fn verify(&self, exe: &Path) -> Result<()> {
        // /tw makes a missing timestamp a warning, and run rejects warnings and errors alike.
        run(Command::new("signtool.exe").args(["verify", "/pa", "/tw"]).arg(exe))?;
        let path = wide(exe);
        let mut file = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: path.as_ptr(),
            ..Default::default()
        };
        let mut info = WINTRUST_DATA {
            cbStruct: size_of::<WINTRUST_DATA>() as u32,
            dwUIChoice: WTD_UI_NONE,
            dwUnionChoice: WTD_CHOICE_FILE,
            Anonymous: WINTRUST_DATA_0 { pFile: &mut file },
            dwStateAction: WTD_STATEACTION_VERIFY,
            ..Default::default()
        };
        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let mut hash = [0u8; 20];
        let mut length = 20;
        // SAFETY: the versioned structures and path live throughout the trust call. Read only
        // the first verified signer's leaf certificate before unconditionally closing the state.
        let ok = unsafe {
            let trusted = WinVerifyTrustEx(null_mut(), &mut action, &mut info) == 0;
            let matches = trusted && !info.hWVTStateData.is_null() && {
                let provider = WTHelperProvDataFromStateData(info.hWVTStateData);
                !provider.is_null()
                    && WTHelperGetProvSignerFromChain(provider, 0, 0, 0).as_ref().is_some_and(|s| {
                        s.csCertChain > 0
                            && s.pasCertChain.as_ref().is_some_and(|cert| {
                                !cert.pCert.is_null()
                                    && CertGetCertificateContextProperty(
                                        cert.pCert,
                                        CERT_SHA1_HASH_PROP_ID,
                                        hash.as_mut_ptr().cast(),
                                        &mut length,
                                    ) != 0
                            })
                    })
            };
            info.dwStateAction = WTD_STATEACTION_CLOSE;
            WinVerifyTrustEx(null_mut(), &mut action, &mut info);
            matches
        };
        if !ok
            || length != 20
            || hash.iter().map(|b| format!("{b:02x}")).collect::<String>() != self.thumbprint
        {
            return Err(io::Error::other("Unexpected Authenticode signer"));
        }
        Ok(())
    }
}

#[test]
fn restricts_timestamp_service_and_certificate_selector() {
    let pin = OsStr::new("0123456789abcdef0123456789abcdef01234567");
    assert!(Signer::new(pin, OsStr::new("https://timestamp.example.com/")).is_ok());
    for url in ["file:///private", "https://id:secret@host/", "/relative", "invalid"] {
        assert!(Signer::new(pin, OsStr::new(url)).is_err());
    }
    assert!(Signer::new(OsStr::new("invalid"), OsStr::new("https://example.com/")).is_err());
}
