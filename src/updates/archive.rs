//! Shared validation used by the Unix installer and the offline release tool.
use super::channel::Channel;
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{self, Cursor, Read},
    path::{Component, Path},
};

pub const MAX_SIZE: usize = 64 * 1024 * 1024;
impl Channel {
    pub fn marker(self, version: &str) -> String {
        format!("{}-v1\n{version}\n", self.stem)
    }
}
const MAX_EXPANDED: u64 = 160 * 1024 * 1024;
const LINUX_FILES: &[&str] = &[
    "snapperdrop",
    "SnapperDrop.release",
    "THIRD-PARTY-NOTICES.txt",
    "io.github.yono92.SnapperDrop.desktop",
    "io.github.yono92.SnapperDrop.png",
];
const MAC_FILES: &[&str] = &[
    "Contents/MacOS/SnapperDrop",
    "Contents/Resources/SnapperDrop.release",
    "Contents/Resources/THIRD-PARTY-NOTICES.txt",
    "Contents/Resources/SnapperDrop.icns",
    "Contents/Info.plist",
    "Contents/_CodeSignature/CodeResources",
];

pub fn root(channel: Channel) -> &'static str {
    if channel == Channel::LINUX {
        "SnapperDrop"
    } else {
        "SnapperDrop.app"
    }
}

pub fn files(channel: Channel) -> &'static [&'static str] {
    if channel == Channel::LINUX {
        LINUX_FILES
    } else {
        MAC_FILES
    }
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn architecture(channel: Channel, bytes: &[u8]) -> bool {
    if bytes.len() < 64 {
        return false;
    }
    match channel {
        Channel::LINUX => bytes.starts_with(b"\x7fELF\x02\x01") && bytes[18..20] == [62, 0],
        Channel::MAC_ARM => bytes.starts_with(&[207, 250, 237, 254, 12, 0, 0, 1]),
        Channel::MAC_INTEL => bytes.starts_with(&[207, 250, 237, 254, 7, 0, 0, 1]),
        _ => false,
    }
}

/// Read each entry under a strict size budget. The callback receives only known regular files.
pub fn inspect(
    channel: Channel,
    version: &str,
    bytes: &[u8],
    mut file: impl FnMut(&str, &[u8]) -> io::Result<()>,
) -> io::Result<String> {
    if bytes.len() > MAX_SIZE {
        return Err(invalid());
    }
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))?;
    if zip.len() > 64 {
        return Err(invalid());
    }
    let expected = files(channel);
    let mut seen = HashSet::new();
    let mut total = 0;
    let mut exe = None;
    for i in 0..zip.len() {
        let item = zip.by_index(i)?;
        let name = item.name().trim_end_matches('/').to_owned();
        if name.is_empty()
            || !name.is_ascii()
            || name.contains(['\\', ':', '\0'])
            || name.split('/').any(|s| matches!(s, "" | "." | ".."))
            || Path::new(&name).components().any(|c| !matches!(c, Component::Normal(_)))
            || item.enclosed_name().is_none()
            || !seen.insert(name.clone())
            || item.unix_mode().is_some_and(|m| !matches!(m & 0o170000, 0 | 0o040000 | 0o100000))
        {
            return Err(invalid());
        }
        let size = item.size();
        if size > MAX_EXPANDED - total {
            return Err(invalid());
        }
        total += size;
        // ditto stores stapled tickets, resource forks and extended attributes in AppleDouble entries.
        let apple = channel != Channel::LINUX && (name == "__MACOSX" || name.starts_with("__MACOSX/"));
        if item.is_dir() {
            if size != 0
                || (!apple
                    && name != root(channel)
                    && !expected
                        .iter()
                        .any(|s| format!("{}/{s}", root(channel)).starts_with(&format!("{name}/"))))
            {
                return Err(invalid());
            }
            continue;
        }
        if apple {
            if !name.rsplit('/').next().is_some_and(|s| s.starts_with("._")) {
                return Err(invalid());
            }
            continue;
        }
        let relative =
            name.strip_prefix(root(channel)).and_then(|n| n.strip_prefix('/')).ok_or_else(invalid)?;
        if !expected.contains(&relative) || size == 0 {
            return Err(invalid());
        }
        let mut data = Vec::new();
        item.take(size + 1).read_to_end(&mut data)?;
        if data.len() as u64 != size {
            return Err(invalid());
        }
        if relative == expected[0] {
            if !architecture(channel, &data) || exe.is_some() {
                return Err(invalid());
            }
            exe = Some(digest(&data));
        }
        if relative == expected[1] && data != channel.marker(version).as_bytes() {
            return Err(invalid());
        }
        file(relative, &data)?;
    }
    if !expected.iter().all(|s| seen.contains(&format!("{}/{s}", root(channel)))) {
        return Err(invalid());
    }
    exe.ok_or_else(invalid)
}
