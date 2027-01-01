mod bundle;
pub(crate) mod video;
pub(crate) mod exports;
pub(crate) mod scroll;
#[cfg(any(windows, target_os = "linux"))]
pub(crate) mod series;
pub(crate) mod composition;
pub mod cleanup;

use crate::domain::{Code, LIMIT};
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage};
use std::{
    fs::File,
    io::{self, BufReader, Cursor, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

#[cfg(any(debug_assertions, test))]
const FIXTURES: [&[u8]; LIMIT] = [
    include_bytes!("../../tests/fixtures/SnapperDrop-test-01.png"),
    include_bytes!("../../tests/fixtures/SnapperDrop-test-02.png"),
    include_bytes!("../../tests/fixtures/SnapperDrop-test-03.png"),
    include_bytes!("../../tests/fixtures/SnapperDrop-test-04.png"),
    include_bytes!("../../tests/fixtures/SnapperDrop-test-05.png"),
];

#[derive(Clone)]
struct Stored {
    png_ref: PathBuf,
    thumbnail: Arc<[u8]>,
    preview: Arc<[u8]>,
    dimensions: (u32, u32),
    stamp: cleanup::Stamp,
}

pub struct Store {
    session: Arc<cleanup::Session>,
    files: Vec<Stored>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    #[ignore = "Measure separately in a fresh process with five synthetic 4K images"]
    fn profile_five_4k_captures() {
        let root = tempfile::tempdir().unwrap();
        let mut album = None;
        let start = Instant::now();
        for index in 0..LIMIT {
            let image = RgbaImage::from_fn(3840, 2160, |x, y| {
                image::Rgba([x as u8, y as u8, (index + 1) as u8, 255])
            });
            let next = Store::captured(root.path(), album.as_ref(), image).unwrap();
            if let Some(old) = album {
                old.release(&[], Instant::now());
            }
            album = Some(next);
        }
        let album = album.unwrap();
        for index in 0..LIMIT {
            let image = album.original(index).unwrap();
            assert_eq!(image.dimensions(), (3840, 2160));
            assert_eq!(image.get_pixel(3839, 2159)[2], (index + 1) as u8);
        }
        eprintln!("Round trip of {LIMIT} 4K captures in {:?}", start.elapsed());
    }

    #[test]
    fn publish_does_not_overwrite_and_cleans_unfinished_files() {
        let root = tempfile::tempdir().unwrap();
        let session = cleanup::Session::create(root.path()).unwrap();
        let path = session.path(0);
        fs::write(&path, b"previous").unwrap();
        let pixels = DynamicImage::new_rgba8(10, 10);
        assert!(publish(&session, 0, pixels, None).is_err());
        session.seal(&[]);
        assert_eq!(fs::read(&path).unwrap(), b"previous");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 3);
    }

    #[test]
    fn exact_original_and_distinct_small_previews() {
        let root = tempfile::tempdir().unwrap();
        let store = Store::fixtures(root.path(), 1).unwrap();
        let (paths, preview) = store.delivery(&[0]).unwrap();
        assert_eq!(fs::read(&paths[0]).unwrap(), FIXTURES[0]);
        assert_eq!(store.dimensions(), vec![(1080, 720)]);
        assert_eq!(image::load_from_memory(&preview).unwrap().width(), 180);
        assert_eq!(image::load_from_memory(&store.thumbnail(0).unwrap()).unwrap().width(), 720);
    }

    #[test]
    fn append_and_edit_leave_previous_transfer_intact() {
        let root = tempfile::tempdir().unwrap();
        let original = Store::fixtures(root.path(), 3).unwrap();
        let old_paths = original.delivery(&[0,1,2]).unwrap().0;
        let edited = original.without(root.path(), 1).unwrap().unwrap();
        let new_paths = edited.delivery(&[0,1]).unwrap().0;
        assert_eq!(fs::read(&new_paths[1]).unwrap(), FIXTURES[2]);
        assert_eq!(fs::read(&old_paths[1]).unwrap(), FIXTURES[1]);
        let pixels = RgbaImage::from_pixel(31, 19, image::Rgba([3, 87, 201, 255]));
        let added = Store::captured(root.path(), Some(&edited), pixels.clone()).unwrap();
        assert_eq!(added.original(2).unwrap(), pixels);
        assert!(added.delivery(&[0,1,2]).is_ok());
        assert!(edited.delivery(&[0,1]).is_ok());
    }

    #[test]
    fn a_failed_rebuild_never_publishes_a_partial_album() {
        let root = tempfile::tempdir().unwrap();
        let original = Store::fixtures(root.path(), 3).unwrap();
        fs::remove_file(&original.files[2].png_ref).unwrap();
        assert!(original.without(root.path(), 1).is_err());
        assert_eq!(fs::read(&original.files[0].png_ref).unwrap(), FIXTURES[0]);
        cleanup::sweep(root.path());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    }
}

fn png_preview(image: &DynamicImage) -> io::Result<Arc<[u8]>> {
    let mut bytes = Cursor::new(Vec::new());
    image.write_to(&mut bytes, ImageFormat::Png).map_err(io::Error::other)?;
    Ok(bytes.into_inner().into())
}

fn publish(session: &cleanup::Session, i: usize, image: DynamicImage, fixture: Option<&[u8]>) -> io::Result<Stored> {
    if image.width() == 0 || image.height() == 0 { return Err(io::ErrorKind::InvalidData.into()); }
    let (thumbnail, preview) = {
        let small = image.thumbnail(720.min(image.width()), 480.min(image.height()));
        let thumbnail = png_preview(&small)?;
        let preview = if small.width() <= 180 && small.height() <= 120 {
            thumbnail.clone()
        } else {
            png_preview(&small.thumbnail(180, 120))?
        };
        (thumbnail, preview)
    };
    let path = session.path(i);
    let mut temp = cleanup::stage(&path)?;
    if let Some(original) = fixture {
        temp.write_all(original)?;
    } else {
        image.write_to(temp.as_file_mut(), ImageFormat::Png).map_err(io::Error::other)?;
    }
    let stamp = session.commit(i, temp)?;
    Ok(Stored {
        png_ref: path, thumbnail, preview, stamp,
        dimensions: (image.width(), image.height()),
    })
}

impl Store {
    fn build(root: &Path, fill: impl FnOnce(&mut Self) -> Result<(), Code>) -> Result<Self, Code> {
        let session = cleanup::Session::create(root).map_err(|_| Code::StorageFailed)?;
        let mut next = Self { session: Arc::new(session), files: Vec::with_capacity(LIMIT) };
        if let Err(error) = fill(&mut next) {
            next.session.seal(&[]);
            return Err(error);
        }
        Ok(next)
    }

    #[cfg(any(debug_assertions, test))]
    pub fn fixtures(root: &Path, count: usize) -> Result<Self, Code> {
        if !(1..=LIMIT).contains(&count) { return Err(Code::InvalidSelection); }
        Self::build(root, |next| {
            for (i, bytes) in FIXTURES.iter().take(count).enumerate() {
                let image = image::load_from_memory(bytes).map_err(|_| Code::StorageFailed)?;
                let file = publish(&next.session, i, image, Some(bytes))
                    .map_err(|_| Code::StorageFailed)?;
                next.files.push(file);
            }
            Ok(())
        })
    }

    // 이전 세대의 경로는 외부 앱에서 계속 읽을 수 있다. 새 세대에만 순번을 부여한다.
    fn copy_from(&mut self, source: &Store, skip: Option<usize>) -> Result<(), Code> {
        for (index, record) in source.files.iter().enumerate() {
            if skip == Some(index) { continue; }
            let mut input = source.open(index)?;
            let path = self.session.path(self.files.len());
            let mut temp = cleanup::stage(&path).map_err(|_| Code::StorageFailed)?;
            let size = io::copy(&mut input, &mut temp).map_err(|_| Code::StorageFailed)?;
            if size != record.stamp.len || !record.stamp.matches_handle(&input) {
                return Err(Code::FileUnavailable);
            }
            let stamp = self.session.commit(self.files.len(), temp).map_err(|_| Code::StorageFailed)?;
            self.files.push(Stored { png_ref: path, stamp, ..record.clone() });
        }
        Ok(())
    }

    pub fn captured(root: &Path, parent: Option<&Store>, pixels: RgbaImage) -> Result<Self, Code> {
        Self::build(root, |next| {
            if let Some(previous) = parent {
                if previous.files.len() >= LIMIT { return Err(Code::BundleFull); }
                next.copy_from(previous, None)?;
            }
            let file = publish(&next.session, next.files.len(), DynamicImage::ImageRgba8(pixels), None)
                .map_err(|_| Code::StorageFailed)?;
            next.files.push(file);
            Ok(())
        })
    }

    pub fn without(&self, root: &Path, index: usize) -> Result<Option<Self>, Code> {
        if index >= self.files.len() { return Err(Code::InvalidSelection); }
        if self.files.len() == 1 { return Ok(None); }
        Self::build(root, |next| next.copy_from(self, Some(index))).map(Some)
    }

    pub(crate) fn open(&self, i: usize) -> Result<File, Code> {
        let record = self.files.get(i).ok_or(Code::InvalidSelection)?;
        if !self.session.valid() || record.png_ref != self.session.path(i)
            || !record.stamp.matches(&record.png_ref) {
            return Err(Code::FileUnavailable);
        }
        let file = File::open(&record.png_ref).map_err(|_| Code::FileUnavailable)?;
        if !record.stamp.matches_handle(&file) { return Err(Code::FileUnavailable); }
        Ok(file)
    }

    pub fn original(&self, i: usize) -> Result<RgbaImage, Code> {
        let file = self.open(i)?;
        let record = &self.files[i];
        let mut reader = ImageReader::with_format(BufReader::new(&file), ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(record.dimensions.0);
        limits.max_image_height = Some(record.dimensions.1);
        reader.limits(limits);
        let img = reader.decode().map_err(|_| Code::FileUnavailable)?;
        if record.dimensions != (img.width(), img.height()) || !record.stamp.matches_handle(&file)
            || !record.stamp.matches(&record.png_ref) {
            return Err(Code::FileUnavailable);
        }
        Ok(img.into_rgba8())
    }

    pub fn dimensions(&self) -> Vec<(u32, u32)> {
        self.files.iter().map(|f| f.dimensions).collect()
    }

    pub fn thumbnail(&self, i: usize) -> Result<Vec<u8>, Code> {
        self.files.get(i).map(|p| p.thumbnail.to_vec()).ok_or(Code::InvalidSelection)
    }

    pub fn release(&self, holds: &[Duration], now: Instant) -> Option<cleanup::Retained> {
        cleanup::Retained::new(self.session.clone(), holds, now)
    }
}
