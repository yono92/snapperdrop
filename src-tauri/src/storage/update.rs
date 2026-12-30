//! 업데이트 설정과 재시작 확인 정보만 다룬다. 전송용 PNG 폴더는 열지 않는다.
use super::cleanup::{directory, regular};
use crate::domain::update::{is_newer, Fault, Preferences, Restart};
use serde::{de::DeserializeOwned, Serialize};
use std::{fs, io::Read, path::{Path, PathBuf}};

const PREFS: &str = "checking.json";
const MARKER: &str = "restart.json";

#[derive(Clone)]
pub struct Files(PathBuf);

impl Files {
    pub fn new(config: &Path) -> Self { Self(config.join("updater-v1")) }

    fn ensure(&self) -> Result<(), Fault> {
        if !self.0.is_absolute() { return Err(Fault::StorageFailed); }
        fs::create_dir_all(&self.0).map_err(|_| Fault::StorageFailed)?;
        if !directory(&self.0) { return Err(Fault::StorageFailed); }
        Ok(())
    }

    fn load<T: DeserializeOwned>(&self, name: &str) -> Result<Option<T>, Fault> {
        if !self.0.try_exists().map_err(|_| Fault::StorageFailed)? { return Ok(None); }
        if !directory(&self.0) { return Err(Fault::StorageFailed); }
        let file = self.0.join(name);
        match fs::symlink_metadata(&file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Ok(_) if regular(&file).is_some_and(|m| m.len() <= 1024) => {}
            _ => return Err(Fault::StorageFailed),
        }
        let mut bytes = Vec::new();
        fs::File::open(file).and_then(|f| f.take(1025).read_to_end(&mut bytes))
            .map_err(|_| Fault::StorageFailed)?;
        if bytes.len() > 1024 { return Err(Fault::StorageFailed); }
        serde_json::from_slice(&bytes).map(Some).map_err(|_| Fault::StorageFailed)
    }

    fn write(&self, name: &str, value: &impl Serialize, replace: bool) -> Result<(), Fault> {
        self.ensure()?;
        let file = self.0.join(name);
        if file.try_exists().map_err(|_| Fault::StorageFailed)? && regular(&file).is_none() {
            return Err(Fault::StorageFailed);
        }
        let mut temp = tempfile::NamedTempFile::new_in(&self.0).map_err(|_| Fault::StorageFailed)?;
        serde_json::to_writer(&mut temp, value).map_err(|_| Fault::StorageFailed)?;
        temp.as_file().sync_all().map_err(|_| Fault::StorageFailed)?;
        if replace { temp.persist(file) } else { temp.persist_noclobber(file) }
            .map(|_| ()).map_err(|_| Fault::StorageFailed)
    }

    pub fn preferences(&self) -> Result<Preferences, Fault> {
        Ok(self.load(PREFS)?.unwrap_or_default())
    }

    pub fn save(&self, prefs: &Preferences) -> Result<(), Fault> {
        self.write(PREFS, prefs, true)
    }

    pub fn pending(&self) -> Result<Option<Restart>, Fault> { self.load(MARKER) }

    pub fn mark(&self, marker: &Restart) -> Result<(), Fault> {
        if !is_newer(&marker.previous_version, &marker.expected_version)? {
            return Err(Fault::InvalidRelease);
        }
        self.write(MARKER, marker, false)
    }

    pub fn consume(&self, marker: &Restart) -> Result<(), Fault> {
        if self.pending()?.as_ref() != Some(marker) { return Err(Fault::RestartFailed); }
        fs::remove_file(self.0.join(MARKER)).map_err(|_| Fault::StorageFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_and_restart_are_independent_atomic_and_minimal() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path());
        assert_eq!(files.preferences().unwrap(), Preferences::default());
        let prefs = Preferences { enabled:true, last_attempt_utc:Some(123) };
        let marker = Restart { previous_version:"0.1.0".into(), expected_version:"0.1.1".into() };
        files.save(&prefs).unwrap();
        files.mark(&marker).unwrap();
        assert!(files.mark(&marker).is_err());
        assert_eq!(files.pending().unwrap(), Some(marker.clone()));
        files.consume(&marker).unwrap();
        assert!(files.pending().unwrap().is_none());
        assert_eq!(files.preferences().unwrap(), prefs);
        let bytes = fs::read_to_string(files.0.join(PREFS)).unwrap();
        assert_eq!(bytes, r#"{"enabled":true,"lastAttemptUtc":123}"#);
        assert!(!root.path().join("transfers-v1").exists());
    }

    #[test]
    fn malformed_settings_or_foreign_marker_never_triggers_installation() {
        let root = tempfile::tempdir().unwrap();
        let files = Files::new(root.path());
        files.ensure().unwrap();
        fs::write(files.0.join(PREFS), b"invalid").unwrap();
        fs::write(files.0.join(MARKER), b"unknown").unwrap();
        assert!(files.preferences().is_err());
        fs::write(files.0.join(PREFS), br#"{"enabled":true}"#).unwrap();
        assert!(files.preferences().is_err());
        let initial = Preferences { enabled:true, last_attempt_utc:None };
        files.save(&initial).unwrap();
        assert_eq!(files.preferences().unwrap(), initial);
        assert!(files.pending().is_err());
        let marker = Restart { previous_version:"0.1.0".into(), expected_version:"0.1.1".into() };
        assert!(files.consume(&marker).is_err());
        assert_eq!(fs::read(files.0.join(MARKER)).unwrap(), b"unknown");
    }
}
