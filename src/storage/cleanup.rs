use crate::domain::{lease::GRACE, LIMIT};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tempfile::{Builder, NamedTempFile};

mod usage;
pub(crate) use usage::Usage;
const PREFIX: &str = "SnapperDrop 전달 ";
const KEY_LEN: usize = 24;
const OWNER: &str = ".owner";
const HOLDS: &str = ".holds";

#[cfg(windows)]
fn linked(m: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x400 != 0
}

#[cfg(not(windows))]
fn linked(m: &Metadata) -> bool { m.file_type().is_symlink() }

pub(super) fn regular(path: &Path) -> Option<Metadata> {
    fs::symlink_metadata(path).ok().filter(|m| !linked(m) && m.is_file())
}

pub(crate) fn directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|m| m.is_dir() && !linked(&m))
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

// 원자적으로 공개하기 전의 이름도 복구 시 정확히 열거할 수 있어야 한다.
pub(super) fn stage(path: &Path) -> io::Result<NamedTempFile> {
    Builder::new()
        .prefix(path.file_name().ok_or(io::ErrorKind::InvalidInput)?)
        .suffix(".writing")
        .rand_bytes(0)
        .tempfile_in(path.parent().ok_or(io::ErrorKind::InvalidInput)?)
}

fn discard_stage(path: &Path) {
    let mut name = path.as_os_str().to_owned();
    name.push(".writing");
    let staged = PathBuf::from(name);
    if regular(&staged).is_some() { let _ = fs::remove_file(staged); }
}

// 파일을 바꿔치기했거나 외부에서 수정했다면 전달과 회수를 모두 중지한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Stamp {
    pub(super) len: u64,
    modified: Duration,
    created: Option<Duration>,
    #[cfg(unix)]
    identity: (u64, u64),
}

impl Stamp {
    pub(super) fn read(meta: Metadata) -> Option<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Some(Self {
            len: meta.len(),
            modified: meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?,
            created: meta.created().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()),
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino()),
        })
    }

    pub(super) fn matches(self, path: &Path) -> bool {
        regular(path).and_then(Self::read) == Some(self)
    }

    pub(super) fn matches_handle(self, file: &File) -> bool {
        file.metadata().ok().and_then(Self::read) == Some(self)
    }
}

pub(super) struct Session {
    dir: PathBuf,
    key: String,
    lock: File,
}

#[cfg(unix)]
impl Drop for Session {
    fn drop(&mut self) {
        // A descriptor inherited during fork can outlive the last Session
        // reference. Release our lock now instead of waiting for exec/close.
        let _ = self.lock.unlock();
    }
}

impl Session {
    pub(super) fn create(root: &Path) -> io::Result<Self> {
        if !root.is_absolute() { return Err(io::ErrorKind::PermissionDenied.into()); }
        fs::create_dir_all(root)?;
        if !directory(root) { return Err(io::ErrorKind::PermissionDenied.into()); }
        let temp = Builder::new().prefix(PREFIX).rand_bytes(KEY_LEN).tempdir_in(root)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(temp.path(), fs::Permissions::from_mode(0o700))?;
        }
        let key = session_key(temp.path()).ok_or(io::ErrorKind::InvalidData)?;
        let mut lock = OpenOptions::new().create_new(true).write(true).read(true)
            .open(temp.path().join(OWNER))?;
        lock.lock()?;
        lock.write_all(key.as_bytes())?;
        lock.sync_all()?;
        // 재귀 삭제를 피하고, 종료 후 유예를 재시작 시점까지 유지한다.
        Ok(Self { dir: temp.keep(), key, lock })
    }

    pub(super) fn path(&self, index: usize) -> PathBuf {
        self.dir.join(format!("SnapperDrop-{}-{:02}.png", self.key, index + 1))
    }

    fn proof(&self, index: usize) -> PathBuf {
        self.dir.join(format!(".owned-{:02}", index + 1))
    }

    pub(super) fn commit(&self, index: usize, tmp: NamedTempFile) -> io::Result<Stamp> {
        if index >= LIMIT || !self.valid() || tmp.path().parent() != Some(self.dir.as_path()) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let file = self.path(index);
        if file.try_exists()? { return Err(io::ErrorKind::AlreadyExists.into()); }
        tmp.as_file().sync_all()?;
        // Windows의 마지막 수정 시각은 쓰기 핸들이 닫힌 뒤 확정된다.
        let path = tmp.into_temp_path();
        let stamp = regular(&path).and_then(Stamp::read).ok_or(io::ErrorKind::InvalidData)?;
        let proof = self.proof(index);
        let mut info = stage(&proof)?;
        serde_json::to_writer(&mut info, &stamp).map_err(io::Error::other)?;
        info.as_file().sync_all()?;
        info.persist_noclobber(&proof).map_err(|e| e.error)?;
        if let Err(error) = path.persist_noclobber(&file) {
            let _ = fs::remove_file(proof);
            return Err(error.error);
        }
        if !stamp.matches(&file) { return Err(io::ErrorKind::InvalidData.into()); }
        Ok(stamp)
    }

    pub(super) fn valid(&self) -> bool {
        if !self.dir.parent().is_some_and(directory) || !directory(&self.dir) { return false; }
        let Some(marker) = regular(&self.dir.join(OWNER)) else { return false; };
        let Ok(locked) = self.lock.metadata() else { return false; };
        if marker.len() != KEY_LEN as u64 || locked.len() != marker.len() { return false; }
        let mut key = [0; KEY_LEN];
        #[cfg(windows)]
        let read = {
            use std::os::windows::fs::FileExt;
            if marker.created().ok() != locked.created().ok() { return false; }
            // Windows에서는 잠근 핸들로 읽어야 한다.
            self.lock.seek_read(&mut key, 0)
        };
        #[cfg(unix)]
        let read = {
            use std::os::unix::fs::{FileExt, MetadataExt};
            if marker.dev() != locked.dev() || marker.ino() != locked.ino() { return false; }
            self.lock.read_at(&mut key, 0)
        };
        read.ok() == Some(KEY_LEN) && key.as_slice() == self.key.as_bytes()
    }

    pub(super) fn remove_png(&self, i: usize) {
        if i >= LIMIT || !self.valid() { return; }
        let file = self.path(i);
        let proof = self.proof(i);
        if !regular(&proof).is_some_and(|m| m.len() <= 512) { return; }
        let Some(stamp) = fs::read(&proof).ok()
            .and_then(|data| serde_json::from_slice::<Stamp>(&data).ok()) else { return; };
        if stamp.matches(&file) {
            if fs::remove_file(file).is_err() { return; }
        } else if !matches!(fs::symlink_metadata(file), Err(e) if e.kind() == io::ErrorKind::NotFound) {
            return;
        }
        let _ = fs::remove_file(proof);
    }

    fn write_holds(&self, seconds: [u64; LIMIT]) -> io::Result<()> {
        if !self.valid() { return Err(io::ErrorKind::PermissionDenied.into()); }
        let mut tmp = stage(&self.dir.join(HOLDS))?;
        serde_json::to_writer(&mut tmp, &seconds).map_err(io::Error::other)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(self.dir.join(HOLDS)).map_err(|e| e.error)?;
        Ok(())
    }

    pub(super) fn seal(&self, holds: &[Duration]) {
        let mut until = [0; LIMIT];
        let now = now_secs();
        for (i, slot) in until.iter_mut().enumerate() {
            let duration = holds.get(i).copied().unwrap_or_default();
            if duration.is_zero() { self.remove_png(i); }
            else { *slot = now + duration.as_secs() + 1; }
        }
        let _ = self.write_holds(until);
    }
}

// 실행 중에는 단조 시계로 파일별 기한을 지킨다. 잠금은 다른 세션의 회수를 막는다.
pub struct Retained {
    session: Arc<Session>,
    until: Vec<(usize, Instant)>,
}

impl Retained {
    pub(super) fn new(session: Arc<Session>, holds: &[Duration], now: Instant) -> Option<Self> {
        session.seal(holds);
        let until: Vec<_> = holds.iter().enumerate()
            .filter(|(_, duration)| !duration.is_zero())
            .map(|(i, duration)| (i, now + *duration)).collect();
        (!until.is_empty()).then_some(Self { session, until })
    }

    pub fn pending(&mut self, now: Instant) -> bool {
        self.until.retain(|&(i, deadline)| {
            if deadline > now { return true; }
            self.session.remove_png(i);
            false
        });
        !self.until.is_empty()
    }
}

fn session_key(dir: &Path) -> Option<String> {
    let token = dir.file_name()?.to_str()?.strip_prefix(PREFIX)?;
    (token.len() == KEY_LEN && token.bytes().all(|b| b.is_ascii_alphanumeric())).then(|| token.to_owned())
}

fn unlocked(dir: PathBuf)->Option<Session>{
    let key = session_key(&dir)?;
    if !directory(&dir) { return None; }
    let owner = dir.join(OWNER);
    if regular(&owner)?.len() != key.len() as u64 { return None; }
    let lock = OpenOptions::new().read(true).write(true).open(&owner).ok()?;
    lock.try_lock().ok()?;
    let session = Session { dir, key, lock };
    if !session.valid() { return None; }
    Some(session)
}
fn recover(dir: PathBuf, now: u64) -> Option<()> {
    let session = unlocked(dir)?;
    let owner = session.dir.join(OWNER);
    let holds = session.dir.join(HOLDS);
    if !holds.try_exists().ok()? {
        discard_stage(&holds);
        for i in 0..LIMIT {
            discard_stage(&session.path(i));
            discard_stage(&session.proof(i));
        }
        // 비정상 종료 시 마지막 드롭 시각을 알 수 없으므로 한 번 더 유예한다.
        session.write_holds([now.checked_add(GRACE.as_secs())?; LIMIT]).ok()?;
        return None;
    }
    if regular(&holds)?.len() > 256 { return None; }
    let deadlines: [u64; LIMIT] = serde_json::from_slice(&fs::read(&holds).ok()?).ok()?;
    for (i, deadline) in deadlines.iter().enumerate() {
        if *deadline <= now { session.remove_png(i); }
    }
    // 알려진 표식 외에 파일이 하나라도 남으면 폴더를 유지한다.
    for entry in fs::read_dir(&session.dir).ok()? {
        let name = entry.ok()?.file_name();
        if name != OWNER && name != HOLDS { return None; }
    }
    let dir = session.dir.clone();
    drop(session);
    if directory(&dir) && regular(&holds).is_some() && regular(&owner).is_some() {
        fs::remove_file(holds).ok()?;
        fs::remove_file(owner).ok()?;
        fs::remove_dir(dir).ok()?;
    }
    Some(())
}

pub fn sweep(root: &Path) {
    if !directory(root) { return; }
    if let Ok(entries) = fs::read_dir(root) {
        let now = now_secs();
        for entry in entries.flatten() { recover(entry.path(), now); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(session: &Session, index: usize, data: &[u8]) {
        let mut temp = stage(&session.path(index)).unwrap();
        temp.write_all(data).unwrap();
        session.commit(index, temp).unwrap();
    }

    #[test]
    fn restart_respects_lock_deadline_and_unowned_files() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        let file = session.path(0);
        write(&session, 0, b"fixture");
        session.write_holds([100,0,0,0,0]).unwrap();
        let other = root.path().join("other.png");
        fs::write(&other,b"protected").unwrap();
        let dir = session.dir.clone();
        recover(dir.clone(),101);
        assert!(file.exists());
        drop(session);
        recover(dir.clone(),99);
        assert!(file.exists());
        recover(dir.clone(),100);
        assert!(!file.exists());
        assert!(!dir.exists());
        assert!(other.exists());
    }

    #[test]
    fn never_recurse_or_delete_an_unrecognized_session() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join(format!("{PREFIX}{}", "a".repeat(24)));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("other.png");
        fs::write(&path,b"protected").unwrap();
        sweep(root.path());
        assert!(path.exists());
    }

    #[test]
    fn a_changed_key_never_authorizes_deletion_of_valid_captures() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        let dir = session.dir.clone();
        let file = session.path(0);
        write(&session, 0, b"original");
        session.write_holds([0; LIMIT]).unwrap();
        drop(session);
        fs::write(dir.join(OWNER), vec![b'!'; KEY_LEN]).unwrap();
        sweep(root.path());
        assert_eq!(fs::read(file).unwrap(), b"original");
    }

    #[test]
    fn restart_after_worker_exits_without_running_destructors() {
        const KEY: &str = "SNAPPERDROP_TEST_CRASH_ROOT";
        if let Some(path) = std::env::var_os(KEY) {
            let session = Session::create(Path::new(&path)).unwrap();
            write(&session, 0, b"complete");
            let mut pending = stage(&session.path(1)).unwrap();
            pending.write_all(b"incomplete").unwrap();
            // A real process exit releases OS locks without sealing or dropping either file.
            std::process::exit(37);
        }
        let root = tempfile::tempdir().unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "storage::cleanup::tests::restart_after_worker_exits_without_running_destructors"])
            .env(KEY, root.path())
            .status().unwrap();
        assert_eq!(status.code(), Some(37));
        let dir = fs::read_dir(root.path()).unwrap().next().unwrap().unwrap().path();
        recover(dir.clone(), 50);
        recover(dir.clone(), 50 + GRACE.as_secs() - 1);
        assert!(dir.exists());
        recover(dir.clone(), 50 + GRACE.as_secs());
        assert!(!dir.exists());
    }

    #[cfg(unix)]
    #[test]
    fn inactive_session_releases_lock_even_with_duplicate_descriptor() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        write(&session, 0, b"complete");
        session.write_holds([100; LIMIT]).unwrap();
        let dir = session.dir.clone();
        let file = session.path(0);
        // A concurrent fork can retain this descriptor until exec closes it.
        let inherited = session.lock.try_clone().unwrap();
        recover(dir.clone(), 100);
        assert!(file.exists(), "the live owner must keep the lock");
        drop(session);
        recover(dir.clone(), 99);
        assert!(file.exists(), "honor the deadline even after the owner exits");
        recover(dir.clone(), 100);
        assert!(!file.exists(), "the stale descriptor must not extend the lock");
        assert!(!dir.exists());
        drop(inherited);
    }

    #[test]
    fn restart_after_crash_discards_only_recognized_writes_and_waits_once() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        write(&session, 0, b"complete");
        let file = session.path(0);
        let dir = session.dir.clone();
        let other = dir.join("user.png.writing");
        fs::write(&other, b"unrelated").unwrap();
        let mut abandoned = vec![];
        for dst in [session.path(1), session.proof(1), dir.join(HOLDS)] {
            let mut temp = stage(&dst).unwrap();
            temp.write_all(b"incomplete").unwrap();
            let (handle, path) = temp.keep().unwrap();
            drop(handle);
            abandoned.push(path);
        }
        drop(session);
        recover(dir.clone(), 50);
        assert!(abandoned.iter().all(|path| !path.exists()));
        recover(dir.clone(), 50 + GRACE.as_secs() - 1);
        assert!(file.exists());
        recover(dir.clone(), 50 + GRACE.as_secs());
        assert!(!file.exists());
        assert_eq!(fs::read(other).unwrap(), b"unrelated");
    }

    #[test]
    fn only_delivered_files_receive_individual_deadlines() {
        let root = tempfile::tempdir().unwrap();
        let session = Arc::new(Session::create(root.path()).unwrap());
        for i in 0..3 { write(&session, i, b"fixture"); }
        let now = Instant::now();
        let mut retained = Retained::new(session.clone(),
            &[Duration::from_secs(12), Duration::ZERO, GRACE], now).unwrap();
        assert!(!session.path(1).exists());
        assert!(retained.pending(now + Duration::from_secs(12)));
        assert!(!session.path(0).exists());
        assert!(session.path(2).exists());
        assert!(!retained.pending(now + GRACE));
        assert!(!session.path(2).exists());
    }

    #[test]
    fn replaced_files_unauthorized_cleanup_and_invalid_metadata_are_ignored() {
        let root = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        write(&session, 0, b"fixture");
        write(&session, 1, b"fixture");
        let first = session.path(0);
        let second = session.path(1);
        fs::write(&first, b"different file").unwrap();
        fs::write(session.proof(1), b"broken").unwrap();
        let dir = session.dir.clone();
        session.seal(&[]);
        drop(session);
        recover(dir.clone(), now_secs());
        assert_eq!(fs::read(first).unwrap(), b"different file");
        assert!(second.exists());
        fs::write(dir.join(OWNER), "z".repeat(24)).unwrap();
        sweep(root.path());
        assert!(second.exists());
    }

    #[cfg(unix)]
    #[test]
    fn skips_symlinked_capture_and_symlinked_directory() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let session = Session::create(root.path()).unwrap();
        let file = session.path(0);
        write(&session, 0, b"fixture");
        let target = outside.path().join("protected");
        fs::rename(&file, &target).unwrap();
        symlink(&target, &file).unwrap();
        let link = root.path().join(format!("{PREFIX}{}", "b".repeat(24)));
        symlink(outside.path(), &link).unwrap();
        session.seal(&[]);
        drop(session);
        sweep(root.path());
        assert!(file.is_symlink() && link.is_symlink());
        assert_eq!(fs::read(target).unwrap(), b"fixture");
    }
}
