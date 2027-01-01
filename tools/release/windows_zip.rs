//! One Windows ZIP contract for packaging, inspecting, signing and assembling.
use super::{archive, invalid, Result, VERSION};
use std::io::{self, Cursor, Read};

pub const EXE: &str = "SnapperDrop.exe";
pub const NOTICE: &str = "THIRD-PARTY-NOTICES.txt";
pub const COPYRIGHT: &str = "COPYRIGHT-library.html";
pub const GUIDE: &str = "START.txt";
pub const FILES: [&str; 4] = [EXE, NOTICE, COPYRIGHT, GUIDE];
pub const TEST: &str = "Internal test build.";

pub(super) fn inspect(
    bytes: &[u8],
    candidate: bool,
    mut check: impl FnMut(&str, &[u8]) -> Result<()>,
) -> Result<String> {
    if bytes.len() > archive::MAX_SIZE {
        return Err(invalid());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    if zip.len() != FILES.len() {
        return Err(invalid());
    }
    let mut digest = String::new();
    for name in FILES {
        let entry = zip.by_name(name)?;
        let len = entry.size();
        if !entry.is_file() || entry.is_symlink() || len == 0 || len > 128 * 1024 * 1024 {
            return Err(invalid());
        }
        let mut data = Vec::new();
        entry.take(len + 1).read_to_end(&mut data)?;
        if data.len() as u64 != len {
            return Err(invalid());
        }
        match name {
            EXE => {
                verify_binary(&data)?;
                #[cfg(windows)]
                {
                    let dir = tempfile::tempdir()?;
                    let exe = dir.path().join(EXE);
                    std::fs::write(&exe, &data)?;
                    super::windows::resources::verify(&exe, candidate)?;
                }
                digest = archive::digest(&data);
            }
            NOTICE | GUIDE => {
                let text = std::str::from_utf8(&data).map_err(|_| invalid())?.trim_start_matches('\u{feff}');
                if text.starts_with(TEST) != candidate {
                    return Err(io::Error::other("Candidate and release packages cannot be interchanged"));
                }
                if name == NOTICE
                    && !candidate
                    && text.lines().next() != Some(&format!("SnapperDrop {VERSION} / Windows x64"))
                {
                    return Err(invalid());
                }
                if name == GUIDE && !text.contains("SnapperDrop | Windows 11 x64") {
                    return Err(invalid());
                }
            }
            _ => {}
        }
        check(name, &data)?;
    }
    Ok(digest)
}

pub(super) fn verify_binary(data: &[u8]) -> Result<()> {
    let off = u32::from_le_bytes(data.get(60..64).ok_or_else(invalid)?.try_into().unwrap()) as usize;
    if !data.starts_with(b"MZ") || data.get(off..off.saturating_add(6)) != Some(b"PE\0\0\x64\x86") {
        return Err(io::Error::other("Expected a Windows x64 executable"));
    }
    let leaked = data.windows(9).any(|s| {
        s[0].is_ascii_alphabetic()
            && matches!(s[1], b':' | b'_')
            && matches!(s[2], b'/' | b'\\' | b'_')
            && s[3..8].eq_ignore_ascii_case(b"Users")
            && matches!(s[8], b'/' | b'\\' | b'_')
    }) || data
        .windows(18)
        .any(|s| s[0].is_ascii_alphabetic() && s[1..].eq_ignore_ascii_case(b"\0:\0\\\0U\0s\0e\0r\0s\0\\\0"));
    if leaked {
        return Err(io::Error::other("Executable contains a local user path"));
    }
    Ok(())
}

#[test]
fn rejects_foreign_cpu_and_local_user_paths() {
    let mut pe = vec![0; 80];
    pe[..2].copy_from_slice(b"MZ");
    pe[60] = 64;
    pe[64..70].copy_from_slice(b"PE\0\0\x64\x86");
    verify_binary(&pe).unwrap();
    for path in [
        b"C:/Users/dev".to_vec(),
        b"D:_users_".to_vec(),
        "C:\\Users\\dev".encode_utf16().flat_map(u16::to_le_bytes).collect(),
    ] {
        let mut data = pe.clone();
        data.extend(path);
        assert!(verify_binary(&data).is_err());
    }
    pe[69] = 0;
    assert!(verify_binary(&pe).is_err());
}
