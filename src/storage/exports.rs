//! Explicit exports live outside the temporary transfer store.
use super::Store;
use crate::domain::Code;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

pub(crate) fn folder(settings: Option<&Path>) -> Result<PathBuf, Code> {
    let path = settings
        .and_then(Path::parent)
        .ok_or(Code::StorageFailed)?
        .join("Captures");
    fs::create_dir_all(&path).map_err(|_| Code::StorageFailed)?;
    if !path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(Code::StorageFailed);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).map_err(|_| Code::StorageFailed)?;
    }
    Ok(path)
}

pub(super) fn publish(mut temp: NamedTempFile, ext: &str) -> Result<PathBuf, Code> {
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Code::StorageFailed)?;
    let dir = temp.path().parent().ok_or(Code::StorageFailed)?;
    let suffix = temp
        .path()
        .file_name()
        .ok_or(Code::StorageFailed)?
        .to_string_lossy();
    let path = dir.join(format!(
        "SnapperDrop-{}-{}.{}",
        timestamp.as_millis(),
        suffix.trim_start_matches('.'),
        ext
    ));
    temp.flush().map_err(|_| Code::StorageFailed)?;
    temp.as_file().sync_all().map_err(|_| Code::StorageFailed)?;
    temp.persist_noclobber(&path).map_err(|_| Code::StorageFailed)?;
    Ok(path)
}

impl Store {
    pub(crate) fn archive_last(&self, settings: Option<&Path>) -> Result<PathBuf, Code> {
        let index = self.files.len().checked_sub(1).ok_or(Code::InvalidSelection)?;
        let mut original = self.open(index)?;
        let mut staged = NamedTempFile::new_in(folder(settings)?).map_err(|_| Code::StorageFailed)?;
        let size = io::copy(&mut original, &mut staged).map_err(|_| Code::StorageFailed)?;
        let stamp = &self.files[index].stamp;
        if size != stamp.len || !stamp.matches_handle(&original) {
            return Err(Code::FileUnavailable);
        }
        publish(staged, "png")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn archive_is_explicit_independent_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let settings = dir.path().join("settings.json");
        let source = Store::fixtures(&dir.path().join("transfers"), 2).unwrap();
        assert!(!dir.path().join("Captures").exists());
        assert!(source.archive_last(None).is_err());
        let one = source.archive_last(Some(&settings)).unwrap();
        let two = source.archive_last(Some(&settings)).unwrap();
        assert_ne!(one, two);
        drop(source);
        assert_eq!(fs::read(one).unwrap(), super::super::FIXTURES[1]);
        assert_eq!(fs::read(two).unwrap(), super::super::FIXTURES[1]);
    }
}
