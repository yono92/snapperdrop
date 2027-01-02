//! Only recognized portable distributions participate in update checks.
#[cfg(unix)]
mod archive;
mod channel;
use channel::Channel;
#[cfg_attr(unix, path = "unix/crypto.rs")]
mod crypto;
mod http;
#[cfg_attr(unix, path = "unix/install.rs")]
mod install;

pub(crate) use install::{acknowledge, apply, prepare, Staged};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = io::Result<T>;
#[cfg(unix)]
const MAX_ZIP: usize = archive::MAX_SIZE;
#[cfg(windows)]
const MAX_ZIP: usize = 64 * 1024 * 1024;
const CHANNEL: Channel = Channel::native();
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

#[cfg(unix)]
pub(crate) fn portable() -> bool {
    #[cfg(target_os="linux")]
    if linux_install().is_some(){return false}
    install::portable()
}

#[cfg(target_os="linux")]
pub(crate) fn linux_install()->Option<&'static str>{
    if std::env::var_os("APPIMAGE").is_some(){return Some("AppImage")}
    let exe=std::env::current_exe().ok()?;
    if exe==Path::new("/usr/bin/snapperdrop") || exe.starts_with("/usr/lib/snapperdrop"){return Some("DEB")}
    None
}

#[cfg(windows)]
pub(crate) fn portable() -> bool {
    use crate::platform::native::integration::{package, Package};
    cfg!(target_arch = "x86_64")
        && option_env!("SNAPPERDROP_CANDIDATE").is_none()
        && package() == Package::Portable
}

fn read(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    fs::File::open(path)?.take(limit as u64 + 1).read_to_end(&mut out)?;
    if out.len() > limit {
        return Err(invalid());
    }
    Ok(out)
}

// The only supported prereleases are numbered previews. Stable sorts after every preview.
fn version(s: &str) -> Result<([u16; 3], bool, u16)> {
    let number = |part: &str| {
        let n: u16 = part.parse().map_err(|_| invalid())?;
        if n.to_string() != part {
            return Err(invalid());
        }
        Ok(n)
    };
    let (core, stable, n) = match s.split_once("-preview.") {
        Some((core, p)) => (core, false, number(p)?),
        None => (s, true, 0),
    };
    let mut parts = core.split('.');
    let mut triple = [0; 3];
    for i in &mut triple {
        *i = number(parts.next().ok_or_else(invalid)?)?;
    }
    if parts.next().is_some() {
        return Err(invalid());
    }
    Ok((triple, stable, n))
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Release {
    pub version: String,
    size: usize,
    sha256: String,
    exe_sha256: String,
    signature: String,
}

impl Release {
    pub(crate) fn notes_url(&self)->Option<String>{
        self.verify().ok()?;
        Some(format!("https://github.com/yono92/snapperdrop/releases/tag/v{}",self.version))
    }
    fn verify(&self) -> Result<()> {
        version(&self.version)?;
        if !(1..=MAX_ZIP).contains(&self.size)
            || [&self.sha256, &self.exe_sha256]
                .iter()
                .any(|s| s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(invalid());
        }
        let signed = CHANNEL.message(&self.version, self.size, &self.sha256, &self.exe_sha256);
        crypto::verify(signed.as_bytes(), &self.signature)
    }

    fn newer(&self) -> Result<bool> {
        self.verify()?;
        Ok(version(&self.version)? > version(VERSION)?)
    }

    fn download(&self) -> Result<Vec<u8>> {
        self.verify()?;
        let path = format!("/yono92/snapperdrop/releases/download/v{}/{}.zip", self.version, CHANNEL.stem);
        let data = http::get("github.com", &path, self.size)?;
        if data.len() != self.size {
            return Err(invalid());
        }
        crypto::matches(&data, &self.sha256)?;
        Ok(data)
    }
}

fn fetch() -> Result<Release> {
    let path = format!("/yono92/snapperdrop/main/updates/{}.json", CHANNEL.id);
    let bytes = http::get("raw.githubusercontent.com", &path, 4096)?;
    let release: Release = serde_json::from_slice(&bytes)?;
    release.verify()?;
    Ok(release)
}

#[derive(Serialize, Deserialize, Default)]
struct Cache {
    checked: u64,
    release: Option<Release>,
    failed: bool,
}

impl Cache {
    fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().ok_or_else(invalid)?;
        fs::create_dir_all(dir)?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut file, self)?;
        file.flush()?;
        file.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) struct Checked {
    pub offer: Option<Release>,
    pub failed: bool,
}

pub(crate) fn check(settings: Option<&Path>, manual: bool) -> Checked {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    #[cfg(windows)]
    let path = settings.map(|p| p.with_file_name("updates.json"));
    #[cfg(unix)]
    let path = settings.map(|p| p.with_file_name(format!("updates-{}.json", CHANNEL.id)));
    check_with(path.as_deref(), manual, now, fetch)
}

fn check_with(
    path: Option<&Path>,
    manual: bool,
    now: u64,
    fetch: impl FnOnce() -> Result<Release>,
) -> Checked {
    let mut cache: Cache = path
        .and_then(|p| read(p, 8192).ok())
        .and_then(|buf| serde_json::from_slice(&buf).ok())
        .unwrap_or_default();
    // A corrupt cache or an offline launch must not suppress a full day of updates.
    if cache.release.as_ref().is_some_and(|release| release.verify().is_err()) {
        cache = Cache::default();
    }
    let interval = if cache.failed { 3600 } else { 86400 };
    if manual || cache.checked == 0 || cache.checked > now || now - cache.checked >= interval {
        cache.checked = now;
        match fetch().and_then(|r| r.verify().map(|_| r)) {
            Ok(release) => {
                cache.release = Some(release);
                cache.failed = false;
            }
            Err(_) => cache.failed = true,
        }
        if let Some(p) = path {
            let _ = cache.save(p);
        }
    }
    let offer = cache.release.filter(|r| match r.newer() {
        Ok(newer) => newer,
        Err(_) => {
            cache.failed = true;
            false
        }
    });
    Checked { offer, failed: cache.failed }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_numeric_and_cannot_be_paths() {
        assert!(version("1.0.0").unwrap() > version("0.1.0-preview.9").unwrap());
        assert!(version("1.0.0").unwrap() > version("1.0.0-preview.99").unwrap());
        assert!(version("0.1.0-preview.10").unwrap() > version("0.1.0-preview.9").unwrap());
        assert!(version("0.1.0").unwrap() > version("0.1.0-preview.99").unwrap());
        assert!(version("0.1.1-preview.1").unwrap() > version("0.1.0").unwrap());
        for bad in ["v1.0.0", "0.2", "1.0.0-preview.01", "1.0.0/../foo", "1.0.0+1", "0.1.0-preview.2\n"] {
            assert!(version(bad).is_err());
        }
    }

    #[test]
    fn daily_checks_survive_relaunch_and_manual_check_bypasses_cache() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("updates.json");
        let path = Some(file.as_path());
        let offline = || Err(invalid());
        assert!(check_with(path, false, 100, offline).failed);
        assert!(check_with(path, false, 3699, || panic!()).failed);
        assert!(check_with(path, false, 3700, offline).failed);
        assert_eq!(serde_json::from_slice::<Cache>(&fs::read(&file).unwrap()).unwrap().checked, 3700);
        assert!(check_with(path, false, 86500, offline).failed);
        assert!(check_with(path, true, 86501, offline).failed);
        assert!(check_with(path, false, 20, offline).failed);
        let c: Cache = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        assert_eq!(c.checked, 20);
    }

    #[test]
    fn unsigned_metadata_and_changed_payloads_fail_closed() {
        let r = Release {
            version: "9.0.0".into(),
            size: 1,
            sha256: "0".repeat(64),
            exe_sha256: "0".repeat(64),
            signature: "0".repeat(128),
        };
        assert!(r.newer().is_err());
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("updates.json");
        Cache { checked: 100, release: Some(r.clone()), failed: false }.save(&path).unwrap();
        let mut requested = false;
        let result = check_with(Some(&path), false, 101, || {
            requested = true;
            Err(invalid())
        });
        assert!(requested && result.failed && result.offer.is_none());
        assert!(crypto::matches(b"altered", &r.sha256).is_err());
        assert!(crypto::matches(b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            .is_ok());
    }

    #[test]
    fn released_windows_signature_is_bound_to_the_target() {
        let r: Release = serde_json::from_str(include_str!("../../updates/windows-x64.json")).unwrap();
        let message = Channel::WINDOWS.message(&r.version, r.size, &r.sha256, &r.exe_sha256);
        crypto::verify(message.as_bytes(), &r.signature).unwrap();
        for channel in [Channel::LINUX, Channel::MAC_ARM, Channel::MAC_INTEL] {
            let other = channel.message(&r.version, r.size, &r.sha256, &r.exe_sha256);
            assert!(crypto::verify(other.as_bytes(), &r.signature).is_err());
        }
    }

    // The release operator explicitly supplies a signed local package or requests a live smoke test.
    #[test]
    fn verify_release_if_requested() {
        if let Some(dir) = std::env::var_os("SNAPPER_VERIFY_PACKAGE") {
            let dir = Path::new(&dir);
            let mut r: Release =
                serde_json::from_slice(&fs::read(dir.join(format!("{}.json", CHANNEL.id))).unwrap()).unwrap();
            assert!(!r.newer().unwrap());
            let zip = fs::read(dir.join(format!("{}.zip", CHANNEL.stem))).unwrap();
            install::test_unpack(&r, &zip);
            r.version = "99.0.0".into();
            assert!(r.newer().is_err());
        }
        if std::env::var_os("SNAPPER_VERIFY_LIVE").is_some() {
            let r = fetch().unwrap();
            assert_eq!(r.version, VERSION);
            install::test_unpack(&r, &r.download().unwrap());
        }
    }
}
