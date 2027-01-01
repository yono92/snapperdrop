//! Shared Unix entry points. The instance socket accepts only the two public launcher actions.
pub(crate) mod desktop;
mod instance;

use super::{Action, Signal};
use crate::domain::Code;
use iced::futures::channel::mpsc::UnboundedSender;
use image::{ImageFormat, ImageReader, RgbaImage};
use std::{
    fs::{self, OpenOptions},
    io::BufReader,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub(super) type Events = UnboundedSender<Signal>;

pub(super) fn base() -> Result<PathBuf, Code> {
    // SAFETY: geteuid takes no arguments and only reads the process credentials.
    let uid = unsafe { libc::geteuid() };
    let path = std::env::temp_dir().join(format!("snapperdrop-{uid}"));
    private(&path, uid).map_err(|_| Code::StorageFailed)?;
    Ok(path)
}

fn private(dir: &Path, uid: u32) -> std::io::Result<()> {
    if !dir.is_absolute() {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    if let Err(e) = fs::DirBuilder::new().mode(0o700).create(dir) {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || meta.uid() != uid || meta.mode() & 0o077 != 0 {
        return Err(std::io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

pub(super) fn read_png(path: &Path) -> Result<RgbaImage, Code> {
    let fail = |_| Code::CaptureFailed;
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(fail)?;
    let meta = file.metadata().map_err(fail)?;
    if !meta.is_file() || meta.len() > 256 * 1024 * 1024 {
        return Err(Code::CaptureFailed);
    }
    let mut reader = ImageReader::with_format(BufReader::new(file), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map(|pixels| pixels.into_rgba8()).map_err(|_| Code::CaptureFailed)
}

pub(super) fn menu(lang: crate::i18n::Language) -> [(&'static str, Signal); 6] {
    [
        (lang.capture(), Signal::Invoke(Action::Capture)),
        (lang.recent(), Signal::Invoke(Action::Recent)),
        (lang.video_key(), Signal::Video(false)),
        (lang.video_pause_key(), Signal::Video(true)),
        (lang.settings(), Signal::Settings),
        (lang.quit_app(), Signal::Quit),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_only_a_regular_png_and_never_removes_the_source() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("result.png");
        let pixels = RgbaImage::new(17, 5);
        pixels.save(&path).unwrap();
        assert_eq!(read_png(&path).unwrap(), pixels);
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&path, &link).unwrap();
        assert!(read_png(&link).is_err());
        assert!(read_png(root.path()).is_err());
        assert!(private(&link, path.metadata().unwrap().uid()).is_err());
        fs::write(&path, b"invalid png").unwrap();
        assert!(read_png(&path).is_err());
        assert!(path.exists());
    }
}
