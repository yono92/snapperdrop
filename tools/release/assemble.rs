//! Combine the four signed packages only after checking each against this checkout.
use super::{archive, crypto, invalid, Channel, Result, VERSION};
use serde::Deserialize;
use std::{fs, io::Read, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    version: String,
    size: usize,
    sha256: String,
    exe_sha256: String,
    signature: String,
}

fn verify(channel: Channel, json: &[u8], bytes: &[u8]) -> Result<String> {
    let r: Feed = serde_json::from_slice(json)?;
    if r.version != VERSION || r.size != bytes.len() || r.size > archive::MAX_SIZE {
        return Err(invalid());
    }
    let message = channel.message(&r.version, r.size, &r.sha256, &r.exe_sha256);
    crypto::verify(message.as_bytes(), &r.signature)?;
    crypto::matches(bytes, &r.sha256)?;
    if channel == Channel::WINDOWS {
        if super::windows_zip::inspect(bytes, false, |_, _| Ok(()))? != r.exe_sha256 {
            return Err(invalid());
        }
    } else if archive::inspect(channel, VERSION, bytes, |_, _| Ok(()))? != r.exe_sha256 {
        return Err(invalid());
    }
    Ok(r.sha256)
}

pub(super) fn collect(dir: &Path) -> Result<()> {
    let out = dir.join(format!("ready-v{VERSION}"));
    if out.try_exists()? {
        return Err(std::io::ErrorKind::AlreadyExists.into());
    }
    let stage = tempfile::tempdir_in(dir)?;
    let mut sums = String::new();
    for channel in [Channel::WINDOWS, Channel::MAC_ARM, Channel::MAC_INTEL, Channel::LINUX] {
        let folder = dir.join(channel.id);
        let asset = format!("{}.zip", channel.stem);
        let feed = format!("{}.json", channel.id);
        let mut json = Vec::new();
        let mut bytes = Vec::new();
        fs::File::open(folder.join(&feed))?.take(4097).read_to_end(&mut json)?;
        if json.len() > 4096 {
            return Err(invalid());
        }
        fs::File::open(folder.join(&asset))?.take(archive::MAX_SIZE as u64 + 1).read_to_end(&mut bytes)?;
        let sum = verify(channel, &json, &bytes)?;
        sums.push_str(&format!("{sum}  {asset}\n"));
        fs::write(stage.path().join(asset), bytes)?;
        fs::write(stage.path().join(feed), json)?;
    }
    fs::write(stage.path().join("SHA256SUMS.txt"), sums)?;
    fs::rename(stage.path(), &out)?;
    println!("{}", out.display());
    Ok(())
}

#[test]
fn incomplete_release_never_creates_a_publishable_directory() {
    let root = tempfile::tempdir().unwrap();
    assert!(collect(root.path()).is_err());
    assert_eq!(root.path().read_dir().unwrap().count(), 0);
}

#[test]
fn unix_payload_requires_the_matching_platform_marker_and_architecture() {
    use std::io::{Cursor, Write};
    let pack = |marker: &str, extra: Option<&str>| {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in archive::files(Channel::LINUX).iter().copied().chain(extra) {
            zip.start_file(format!("SnapperDrop/{name}"), zip::write::SimpleFileOptions::default()).unwrap();
            let mut data = vec![0; 64];
            if name == "snapperdrop" {
                data[..6].copy_from_slice(b"\x7fELF\x02\x01");
                data[18] = 62;
            } else if name == "SnapperDrop.release" {
                data = Channel::LINUX.marker(marker).into_bytes();
            }
            zip.write_all(&data).unwrap();
        }
        zip.finish().unwrap().into_inner()
    };
    let check = |channel, data: &[u8]| archive::inspect(channel, VERSION, data, |_, _| Ok(()));
    let ok = pack(VERSION, None);
    assert!(check(Channel::LINUX, &ok).is_ok());
    assert!(check(Channel::MAC_ARM, &ok).is_err());
    assert!(check(Channel::LINUX, &pack("candidate", None)).is_err());
    for extra in ["../outside", "extra", "dir/link", "bad\\name"] {
        assert!(check(Channel::LINUX, &pack(VERSION, Some(extra))).is_err());
    }
}
