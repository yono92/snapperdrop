use super::{crypto, invalid, read, Release, Result, MAX_ZIP};
use std::{
    env, fs,
    io::{self, Seek, Write},
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    ptr::null_mut,
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};
use tempfile::{Builder, TempDir};
use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::{
        SystemInformation::GetSystemDirectoryW,
        Threading::{OpenProcess, WaitForSingleObject, CREATE_NO_WINDOW, PROCESS_SYNCHRONIZE},
    },
};

const EXE: &str = "SnapperDrop.exe";
const HELPER: &str = "previous.exe";
const PREFIX: &str = ".snapperdrop-update-";
const ACK: &str = "SNAPPERDROP_UPDATE_STAGE";
const LIMIT: usize = 128 * 1024 * 1024;
const DOCS: [(&str, &str); 3] = [
    ("START.txt", "SnapperDrop | Windows 11 x64"),
    ("THIRD-PARTY-NOTICES.txt", "SnapperDrop "),
    ("COPYRIGHT-library.html", "Copyright notices for The Rust Standard Library"),
];

#[cfg_attr(test, derive(Default))]
pub(crate) struct Staged(Mutex<Option<TempDir>>);

fn verified_zip(release: &Release, bytes: &[u8]) -> Result<()> {
    release.verify()?;
    if bytes.len() != release.size {
        return Err(invalid());
    }
    crypto::matches(bytes, &release.sha256)
}

// Never extract an unsigned archive. Feed the already verified bytes through an
// anonymous file and extract only the four distribution files into an empty folder.
fn unpack(release: &Release, bytes: &[u8], dest: &Path) -> Result<TempDir> {
    verified_zip(release, bytes)?;
    let mut archive = tempfile::tempfile_in(dest)?;
    archive.write_all(bytes)?;
    archive.rewind()?;
    let fresh = tempfile::tempdir_in(dest)?;
    let mut sys = [0u16; 512];
    // SAFETY: Buffer length is in UTF-16 code units. Do not search PATH for tar.
    let n = unsafe { GetSystemDirectoryW(sys.as_mut_ptr(), sys.len() as u32) } as usize;
    if n == 0 || n >= sys.len() {
        return Err(invalid());
    }
    let tar = PathBuf::from(std::ffi::OsString::from_wide(&sys[..n])).join("tar.exe");
    let status = Command::new(tar)
        .creation_flags(CREATE_NO_WINDOW)
        .current_dir(fresh.path())
        .stdin(archive)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args(["-xf", "-", EXE])
        .args(DOCS.map(|d| d.0))
        .status()?;
    if !status.success() {
        return Err(invalid());
    }
    for name in DOCS.map(|d| d.0).into_iter().chain([EXE]) {
        let meta = fs::symlink_metadata(fresh.path().join(name))?;
        if !meta.is_file() || meta.len() > LIMIT as u64 {
            return Err(invalid());
        }
    }
    crypto::matches(&read(&fresh.path().join(EXE), LIMIT)?, &release.exe_sha256)?;
    Ok(fresh)
}

fn current() -> Result<PathBuf> {
    let path = env::current_exe()?;
    if !path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.eq_ignore_ascii_case(EXE)) {
        return Err(invalid());
    }
    Ok(path)
}

pub(crate) fn prepare(release: &Release) -> Result<Staged> {
    if !super::portable() || !release.newer()? {
        return Err(invalid());
    }
    let exe = current()?;
    let dir = Builder::new().prefix(PREFIX).rand_bytes(16).tempdir_in(exe.parent().ok_or_else(invalid)?)?;
    let zip = release.download()?;
    // Preflight extraction while the user's current session is still open.
    unpack(release, &zip, dir.path())?;
    fs::write(dir.path().join("update.zip"), zip)?;
    fs::write(dir.path().join("release.json"), serde_json::to_vec(release)?)?;
    fs::copy(&exe, dir.path().join(HELPER))?;
    Ok(Staged(Mutex::new(Some(dir))))
}

impl Staged {
    pub(crate) fn launch(&self) -> Result<()> {
        let mut slot = self.0.lock().map_err(|_| invalid())?;
        let dir = slot.as_ref().ok_or_else(invalid)?;
        let helper = dir.path().join(HELPER);
        let exe = current()?;
        // The helper must still be an exact copy of the running executable.
        // Deny writes and replacement between verification and CreateProcess.
        let locked = fs::OpenOptions::new().read(true).share_mode(1).open(&helper)?;
        if read(&helper, LIMIT)? != read(&exe, LIMIT)? {
            return Err(invalid());
        }
        Command::new(helper)
            .arg("--apply-update")
            .arg(process::id().to_string())
            .current_dir(dir.path())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        drop(locked);
        let _ = slot.take().unwrap().keep();
        Ok(())
    }
}

fn valid_name(s: &str) -> bool {
    s.strip_prefix(PREFIX).is_some_and(|t| t.len() == 16 && t.bytes().all(|b| b.is_ascii_alphanumeric()))
}

fn wait_for_exit(pid: u32) -> Result<()> {
    // SAFETY: Synchronize access only. An exited process may already have gone away.
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if handle == null_mut() {
            let err = io::Error::last_os_error();
            return if err.raw_os_error() == Some(87) { Ok(()) } else { Err(err) };
        }
        let outcome = WaitForSingleObject(handle, 30000);
        CloseHandle(handle);
        if outcome != WAIT_OBJECT_0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
    }
    Ok(())
}

fn start(exe: &Path, stage: &Path, rollback: bool) -> Result<()> {
    let mut cmd = Command::new(exe);
    cmd.current_dir(exe.parent().ok_or_else(invalid)?)
        .arg("--recent")
        .env(ACK, stage.file_name().ok_or_else(invalid)?)
        .env("SNAPPERDROP_UPDATE_PID", process::id().to_string())
        .env_remove("SNAPPERDROP_ROLLBACK");
    if rollback {
        cmd.env("SNAPPERDROP_ROLLBACK", "1").spawn()?;
        return Ok(());
    }
    let mut child = cmd.spawn()?;
    let deadline = Instant::now() + Duration::from_secs(35);
    loop {
        if child.try_wait()?.is_some() {
            return Err(invalid());
        }
        if stage.join("ready").is_file() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            return Err(io::ErrorKind::TimedOut.into());
        }
        sleep(Duration::from_millis(100));
    }
}

// Each replacement is same-volume and atomic. Keep a private backup of every
// replaced file until the new UI reports Ready. Do not touch unrelated documents.
fn replace(root: &Path, fresh: &Path, stage: &Path, restart: impl FnOnce() -> Result<()>) -> Result<()> {
    let mut replaced = Vec::new();
    let result = (|| {
        for (name, marker) in DOCS.into_iter().chain([(EXE, "")]) {
            let target = root.join(name);
            if name != EXE {
                if !fs::symlink_metadata(&target).is_ok_and(|m| m.is_file() && m.len() <= 8_388_608) {
                    continue;
                }
                let data = read(&target, 8_388_608)?;
                if !String::from_utf8_lossy(&data[..data.len().min(512)]).contains(marker) {
                    continue;
                }
            }
            let backup = stage.join(format!("backup-{name}"));
            fs::copy(&target, &backup)?;
            fs::rename(fresh.join(name), &target)?;
            replaced.push((target, backup));
        }
        restart()
    })();
    if result.is_err() {
        for (target, backup) in replaced.into_iter().rev() {
            retry_rename(&backup, &target)?;
        }
    }
    result
}

fn retry_rename(src: &Path, dst: &Path) -> Result<()> {
    for _ in 0..40 {
        if fs::rename(src, dst).is_ok() {
            return Ok(());
        }
        sleep(Duration::from_millis(100));
    }
    fs::rename(src, dst)
}

pub(crate) fn apply(pid: u32) -> Result<()> {
    let helper = env::current_exe()?;
    let stage = helper.parent().ok_or_else(invalid)?;
    if helper.file_name().and_then(|p| p.to_str()) != Some(HELPER)
        || !stage.file_name().and_then(|s| s.to_str()).is_some_and(valid_name)
        || !super::portable()
    {
        return Err(invalid());
    }
    let root = stage.parent().ok_or_else(invalid)?;
    let exe = root.join(EXE);
    wait_for_exit(pid)?;
    let original = read(&helper, LIMIT)?;
    if read(&exe, LIMIT)? != original {
        return Err(invalid());
    }
    let update = || -> Result<()> {
        let release: Release = serde_json::from_slice(&read(&stage.join("release.json"), 4096)?)?;
        if !release.newer()? {
            return Err(invalid());
        }
        let zip = read(&stage.join("update.zip"), MAX_ZIP)?;
        let fresh = unpack(&release, &zip, stage)?;
        replace(root, fresh.path(), stage, || start(&exe, stage, false))
    };
    if update().is_err() {
        // Never start a partial or unexpected executable, even on recovery.
        if read(&exe, LIMIT)? != original {
            return Err(invalid());
        }
        start(&exe, stage, true)?;
    }
    Ok(())
}

// Called only by the primary instance once its first card has opened.
pub(crate) fn acknowledge() {
    let Some(name) = env::var(ACK).ok().filter(|s| valid_name(s)) else { return };
    let Some(pid) = env::var("SNAPPERDROP_UPDATE_PID").ok().and_then(|p| p.parse().ok()) else { return };
    let Ok(exe) = current() else { return };
    let Some(root) = exe.parent() else { return };
    let stage = root.join(name);
    if !fs::symlink_metadata(&stage).is_ok_and(|m| m.is_dir() && !m.is_symlink()) {
        return;
    }
    if fs::File::create_new(stage.join("ready")).is_err() {
        return;
    }
    // Wait for the helper to release its executable. Never recursively remove a directory.
    let _ = std::thread::Builder::new().name("update-cleanup".into()).spawn(move || {
        if wait_for_exit(pid).is_err() {
            return;
        }
        for _ in 0..200 {
            sleep(Duration::from_millis(100));
            if fs::remove_file(stage.join(HELPER)).is_ok() {
                for file in ["ready", "release.json", "update.zip"] {
                    let _ = fs::remove_file(stage.join(file));
                }
                for file in DOCS.map(|d| d.0).into_iter().chain([EXE]) {
                    let _ = fs::remove_file(stage.join(format!("backup-{file}")));
                }
                let _ = fs::remove_dir(stage);
                break;
            }
        }
    });
}

#[cfg(test)]
pub(super) fn test_unpack(release: &Release, bytes: &[u8]) {
    let root = tempfile::tempdir().unwrap();
    unpack(release, bytes, root.path()).unwrap();
    let mut tampered = bytes.to_vec();
    tampered[0] ^= 1;
    assert!(unpack(release, &tampered, root.path()).is_err());
}

#[cfg(test)]
mod tests {
    use super::*;

    // Only the disposable hosted job can launch a second copy of the application.
    // Local runs verify the exact public files and staging without changing a live session.
    #[test]
    #[ignore = "requires two published Windows versions and network access"]
    fn published_windows_restart() -> Result<()> {
        use super::super::{http, version};

        let Some(from) = env::var("SNAPPER_FROM").ok() else { return Ok(()) };
        let to = env::var("SNAPPER_TO").map_err(|_| invalid())?;
        assert!(version(&from)? < version(&to)?);
        let fetch = |v: &str| -> Result<(Release, Vec<u8>)> {
            let path = format!("/yono92/snapperdrop/releases/download/v{v}/windows-x64.json");
            let release: Release = serde_json::from_slice(&http::get("github.com", &path, 4096)?)?;
            assert_eq!(release.version, v);
            let zip = release.download()?;
            Ok((release, zip))
        };
        let (old, previous) = fetch(&from)?;
        let (new, mut update) = fetch(&to)?;
        let temp = tempfile::tempdir()?;
        let installed = unpack(&old, &previous, temp.path())?;
        let reference = unpack(&new, &update, temp.path())?;
        let files = |dir: &Path| -> Result<Vec<Vec<u8>>> {
            DOCS.map(|d| d.0).into_iter().chain([EXE]).map(|name| read(&dir.join(name), LIMIT)).collect()
        };
        let expected = match env::var("SNAPPER_SCENARIO").as_deref() {
            Ok("damaged") => {
                update[0] ^= 1;
                files(installed.path())?
            }
            Ok("upgrade") => files(reference.path())?,
            _ => return Err(invalid()),
        };
        let stage = Builder::new().prefix(PREFIX).rand_bytes(16).tempdir_in(installed.path())?;
        let helper = stage.path().join(HELPER);
        fs::copy(installed.path().join(EXE), &helper)?;
        fs::write(stage.path().join("update.zip"), update)?;
        fs::write(stage.path().join("release.json"), serde_json::to_vec(&new)?)?;
        println!("Verified and staged {from} -> {to}");
        if env::var("RUNNER_ENVIRONMENT").as_deref() != Ok("github-hosted") {
            assert!(env::var_os("GITHUB_ACTIONS").is_none(), "requires a disposable hosted runner");
            return Ok(());
        }
        // The helper waits for this short-lived process instead of the test process.
        let mut parent = Command::new("rustc").arg("-V").spawn()?;
        let mut child = Command::new(helper)
            .current_dir(stage.path())
            .args(["--apply-update", &parent.id().to_string()])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn()?;
        assert!(parent.wait()?.success());
        assert!(child.wait()?.success());
        // Only the primary app removes the stage, after its first card opens.
        let deadline = Instant::now() + Duration::from_secs(45);
        while stage.path().try_exists()? && Instant::now() < deadline {
            sleep(Duration::from_millis(100));
        }
        assert!(!stage.path().try_exists()?, "the restarted app did not acknowledge and clean up");
        assert!(files(installed.path())? == expected, "incorrect distribution after restart");
        println!("First card acknowledged, staging removed, all four files matched");
        Ok(())
    }

    // Opt-in. Use two real public distributions with their original signatures.
    // Never launch over the user's single-instance app or modify its installation.
    #[test]
    fn swap_signed_windows_releases_and_roll_back_if_requested() {
        let Some(previous) = env::var_os("SNAPPER_VERIFY_PREVIOUS") else { return };
        let current = env::var_os("SNAPPER_VERIFY_PACKAGE").expect("supply both package directories");
        let root = tempfile::tempdir().unwrap();
        let load = |dir: &Path| {
            let release: Release = serde_json::from_slice(&read(&dir.join("windows-x64.json"), 4096).unwrap()).unwrap();
            let zip = read(&dir.join("SnapperDrop-Windows-x64.zip"), MAX_ZIP).unwrap();
            let files = unpack(&release, &zip, root.path()).unwrap();
            (release, files)
        };
        let (old, installed) = load(Path::new(&previous));
        let (new, reference) = load(Path::new(&current));
        assert!(super::super::version(&new.version).unwrap() > super::super::version(&old.version).unwrap());
        let files = |dir: &Path| {
            DOCS.map(|d| d.0).into_iter().chain([EXE])
                .map(|name| fs::read(dir.join(name)).unwrap()).collect::<Vec<_>>()
        };
        let original = files(installed.path());
        let updated = files(reference.path());
        assert_ne!(old.exe_sha256, new.exe_sha256);
        fs::write(installed.path().join("user.txt"), b"preserve").unwrap();
        for fail in [true, false] {
            let stage = tempfile::tempdir_in(installed.path()).unwrap();
            let (_, fresh) = load(Path::new(&current));
            let status = replace(installed.path(), fresh.path(), stage.path(), || {
                assert!(files(installed.path()) == updated);
                if fail { Err(io::ErrorKind::TimedOut.into()) } else { Ok(()) }
            });
            assert_eq!(status.is_err(), fail);
            let expected = if fail { &original } else { &updated };
            assert!(&files(installed.path()) == expected);
            assert_eq!(fs::read(installed.path().join("user.txt")).unwrap(), b"preserve");
        }
    }

    #[test]
    fn restart_failure_or_partial_swap_restores_previous_distribution() {
        for fail in [0, 1, 2] {
            let root = tempfile::tempdir().unwrap();
            let stage = tempfile::tempdir_in(root.path()).unwrap();
            let fresh = tempfile::tempdir_in(stage.path()).unwrap();
            for (name, value) in
                [(EXE, "original"), ("START.txt", DOCS[0].1), ("THIRD-PARTY-NOTICES.txt", "user file")]
            {
                fs::write(root.path().join(name), value).unwrap();
                if fail != 2 || name != EXE {
                    fs::write(fresh.path().join(name), "new").unwrap();
                }
            }
            let result = replace(root.path(), fresh.path(), stage.path(), || {
                assert_eq!(fs::read(root.path().join(EXE)).unwrap(), b"new");
                if fail == 1 {
                    Err(invalid())
                } else {
                    Ok(())
                }
            });
            assert_eq!(result.is_ok(), fail == 0);
            for (name, before) in [(EXE, "original"), ("START.txt", DOCS[0].1)] {
                assert_eq!(
                    fs::read_to_string(root.path().join(name)).unwrap(),
                    if fail == 0 { "new" } else { before }
                );
            }
            assert_eq!(fs::read(root.path().join(DOCS[1].0)).unwrap(), b"user file");
        }
        for s in ["../file", ".snapperdrop-update-..", ".snapperdrop-update-abc/defabcdefghi"] {
            assert!(!valid_name(s));
        }
    }
}
