//! No external paths in the update command. The running app passes a private anonymous file
//! as stdin to a second copy of itself. Only the signed payload determines the new contents.
use super::{archive, crypto, invalid, read, Release, Result, CHANNEL, MAX_ZIP, VERSION};
use std::{
    env,
    ffi::CString,
    fs::{self, File},
    io::{self, Read, Seek, Write},
    os::{
        fd::AsFd,
        unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, PermissionsExt},
        },
    },
    path::{Path, PathBuf},
    process::{self, Command, Stdio},
    sync::Mutex,
    thread::sleep,
    time::{Duration, Instant},
};
use tempfile::{Builder, TempDir};

#[cfg_attr(test, derive(Default))]
pub(crate) struct Staged(Mutex<Option<File>>);

fn executable(root: &Path) -> PathBuf {
    root.join(archive::files(CHANNEL)[0])
}

fn current() -> Result<PathBuf> {
    let exe = env::current_exe()?.canonicalize()?;
    let suffix = Path::new(archive::files(CHANNEL)[0]);
    let root = exe.ancestors().nth(suffix.components().count()).ok_or_else(invalid)?;
    if CHANNEL.id.is_empty() || !root.ends_with(archive::root(CHANNEL)) || executable(root) != exe {
        return Err(invalid());
    }
    validate(root, VERSION)?;
    Ok(root.to_owned())
}

pub(crate) fn portable() -> bool {
    current().is_ok()
}

fn validate(root: &Path, version: &str) -> Result<()> {
    fn walk(root: &Path, dir: &Path) -> Result<()> {
        // SAFETY: geteuid has no arguments or side effects.
        let uid = unsafe { libc::geteuid() };
        let entries = archive::files(CHANNEL);
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o022 != 0 {
            return Err(invalid());
        }
        for item in fs::read_dir(dir)? {
            let path = item?.path();
            let relative = path.strip_prefix(root).map_err(|_| invalid())?;
            let meta = path.symlink_metadata()?;
            if meta.is_dir() && entries.iter().any(|n| Path::new(n).starts_with(relative)) {
                walk(root, &path)?;
            } else if !meta.is_file()
                || meta.uid() != uid
                || meta.mode() & 0o022 != 0
                || !entries.iter().any(|n| relative == Path::new(n))
            {
                // Never retire an installation containing extra files, links or user data.
                return Err(invalid());
            }
        }
        Ok(())
    }
    walk(root, root)?;
    let files = archive::files(CHANNEL);
    if !files.iter().all(|n| root.join(n).is_file())
        || read(&root.join(files[1]), 128)? != CHANNEL.marker(version).as_bytes()
        || executable(root).metadata()?.permissions().mode() & 0o100 == 0
    {
        return Err(invalid());
    }
    Ok(())
}

fn stage(root: &Path, release: &Release, bytes: &[u8]) -> Result<TempDir> {
    if !release.newer()? || bytes.len() != release.size {
        return Err(invalid());
    }
    crypto::matches(bytes, &release.sha256)?;
    let dir = Builder::new().prefix(".snapperdrop-update-").tempdir_in(root.parent().ok_or_else(invalid)?)?;
    let next = dir.path().join(archive::root(CHANNEL));
    #[cfg(target_os = "linux")]
    {
        fs::create_dir(&next)?;
        fs::set_permissions(&next, fs::Permissions::from_mode(0o755))?;
        archive::inspect(CHANNEL, &release.version, bytes, |name, data| {
            let path = next.join(name);
            let mut out = File::create_new(&path)?;
            out.write_all(data)?;
            if path == executable(&next) {
                out.set_permissions(fs::Permissions::from_mode(0o755))?;
            } else {
                out.set_permissions(fs::Permissions::from_mode(0o644))?;
            }
            out.sync_all()
        })?;
    }
    #[cfg(target_os = "macos")]
    {
        archive::inspect(CHANNEL, &release.version, bytes, |_, _| Ok(()))?;
        let zip = dir.path().join("package.zip");
        fs::write(&zip, bytes)?;
        // ditto preserves the notarization ticket and extended attributes.
        let extract = Command::new("/usr/bin/ditto").args(["-x", "-k"]).arg(&zip).arg(dir.path()).output()?;
        if !extract.status.success()
            || !Command::new("/usr/bin/codesign")
                .args([
                    "--verify",
                    "--strict",
                    "--deep",
                    "-R",
                    "anchor apple generic and identifier \"io.github.yono92.SnapperDrop\"",
                ])
                .arg(&next)
                .output()?
                .status
                .success()
            || !Command::new("/usr/sbin/spctl")
                .args(["--assess", "--type", "execute"])
                .arg(&next)
                .output()?
                .status
                .success()
        {
            return Err(invalid());
        }
    }
    validate(&next, &release.version)?;
    crypto::matches(&read(&executable(&next), 128 * 1024 * 1024)?, &release.exe_sha256)?;
    Ok(dir)
}

pub(crate) fn prepare(release: &Release) -> Result<Staged> {
    let root = current()?;
    if !release.newer()? {
        return Err(invalid());
    }
    let bytes = release.download()?;
    // Preflight permissions, extraction and platform checks before the user closes the app.
    stage(&root, release, &bytes)?.close()?;
    let mut input = tempfile::tempfile()?;
    let meta = serde_json::to_vec(release)?;
    input.write_all(&(meta.len() as u32).to_le_bytes())?;
    input.write_all(&meta)?;
    input.write_all(&bytes)?;
    input.rewind()?;
    Ok(Staged(Mutex::new(Some(input))))
}

impl Staged {
    pub(crate) fn launch(&self) -> Result<()> {
        let root = current()?;
        let file = self.0.lock().map_err(|_| invalid())?.take().ok_or_else(invalid)?;
        Command::new(executable(&root))
            .arg("--apply-update")
            .arg(process::id().to_string())
            .current_dir(root.parent().ok_or_else(invalid)?)
            .stdin(file)
            .spawn()?;
        Ok(())
    }
}

// Both directories are on the same filesystem. Unsupported filesystems fail before any change.
fn exchange(a: &Path, b: &Path) -> Result<()> {
    let a = CString::new(a.as_os_str().as_bytes()).map_err(|_| invalid())?;
    let b = CString::new(b.as_os_str().as_bytes()).map_err(|_| invalid())?;
    // SAFETY: both paths are absolute, NUL-terminated and live until the call returns.
    let status = unsafe {
        #[cfg(target_os = "linux")]
        {
            libc::renameat2(libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_EXCHANGE)
        }
        #[cfg(target_os = "macos")]
        {
            libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_SWAP)
        }
    };
    if status == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

const READY: &[u8] = b"SnapperDrop-ready\n";
pub(crate) fn acknowledge() {
    if env::var_os("SNAPPERDROP_UPDATE_ACK").is_some() {
        let _ = io::stdout().write_all(READY);
    }
}

fn start(root: &Path, rollback: bool) -> Result<()> {
    let mut cmd = Command::new(executable(root));
    cmd.arg("--recent")
        .current_dir(root)
        .stdin(Stdio::null())
        .env_remove("SNAPPERDROP_UPDATE_ACK")
        .env_remove("SNAPPERDROP_ROLLBACK");
    if rollback {
        cmd.env("SNAPPERDROP_ROLLBACK", "1").spawn()?;
        return Ok(());
    }
    let mut ack = tempfile::tempfile()?;
    let mut child = cmd.env("SNAPPERDROP_UPDATE_ACK", "1").stdout(ack.try_clone()?).spawn()?;
    let deadline = Instant::now() + Duration::from_secs(35);
    loop {
        if child.try_wait()?.is_some() {
            return Err(invalid());
        }
        if ack.metadata()?.len() == READY.len() as u64 {
            ack.rewind()?;
            let mut data = [0; READY.len()];
            ack.read_exact(&mut data)?;
            if data == READY {
                return Ok(());
            }
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            child.wait()?;
            return Err(io::ErrorKind::TimedOut.into());
        }
        sleep(Duration::from_millis(100));
    }
}

fn replace(root: &Path, dir: TempDir, launch: impl FnOnce() -> Result<()>) -> Result<()> {
    let next = dir.path().join(archive::root(CHANNEL));
    exchange(root, &next)?;
    if let Err(error) = launch() {
        if let Err(e) = exchange(root, &next) {
            // The sole old installation is still here. Never run TempDir cleanup over it.
            let _ = dir.keep();
            return Err(e);
        }
        return Err(error);
    }
    // A file manager may have added a file between the last check and the swap.
    if validate(&next, VERSION).is_err() {
        let _ = dir.keep();
    }
    Ok(())
}

fn receive(root: &Path, mut input: File) -> Result<TempDir> {
    let m = input.metadata()?;
    if !m.is_file() || m.len() > (MAX_ZIP + 4100) as u64 {
        return Err(invalid());
    }
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let len = u32::from_le_bytes(size) as usize;
    if len > 4096 {
        return Err(invalid());
    }
    let mut json = vec![0; len];
    input.read_exact(&mut json)?;
    let release: Release = serde_json::from_slice(&json)?;
    let mut bytes = Vec::new();
    input.take(MAX_ZIP as u64 + 1).read_to_end(&mut bytes)?;
    stage(root, &release, &bytes)
}

pub(crate) fn apply(pid: u32) -> Result<()> {
    let root = current()?;
    let lock = File::open(&root)?;
    lock.try_lock().map_err(|_| invalid())?;
    let staged = receive(&root, File::from(io::stdin().as_fd().try_clone_to_owned()?));
    let deadline = Instant::now() + Duration::from_secs(30);
    // SAFETY: getppid reads the current process's parent identifier only.
    while unsafe { libc::getppid() } as u32 == pid {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        sleep(Duration::from_millis(100));
    }
    let result = staged.and_then(|dir| {
        validate(&root, VERSION)?;
        replace(&root, dir, || start(&root, false))
    });
    if result.is_err() {
        start(&root, true)?;
    }
    result
}

#[cfg(test)]
pub(super) fn test_unpack(release: &Release, zip: &[u8]) {
    release.verify().unwrap();
    assert_eq!(release.version, VERSION);
    assert_eq!(release.size, zip.len());
    crypto::matches(zip, &release.sha256).unwrap();
    let digest = archive::inspect(CHANNEL, VERSION, zip, |_, _| Ok(())).unwrap();
    assert_eq!(digest, release.exe_sha256);
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
