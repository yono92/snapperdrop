//! Local evaluation only. A media package can never enter the four-file updater.
//! Use the unchanged, separately obtained vendor archive. This command has no network client.
use super::*;
use crate::archive;
use std::io::Read;
use zip::ZipArchive;

const VENDOR: &str = "ffmpeg-9.1-essentials_build";
const ARCHIVE_SHA: &str = "b9bbbb3acece000cbeec994f856649354e52c773807841e78908374b24d658fd";
const ENCODER_SHA: &str = "ed8f66cb877087a96f5bbb40a2944f0e764f2ad8870d5cb647360d912e62bc07";
const VENDOR_BYTES: u64 = 119_467_219;
pub(super) const EXTRAS: &[&str] = &[
    "ffmpeg.exe",
    "FFmpeg-GPLv3.txt",
    "FFmpeg-README.txt",
    "MEDIA.txt",
];

fn read_limited(path: &Path, max: u64) -> Result<Vec<u8>> {
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > max {
        return Err(invalid());
    }
    Ok(bytes)
}

fn vendor_files(input: &Path, stage: &Path) -> Result<()> {
    let bytes = read_limited(input, VENDOR_BYTES)?;
    if bytes.len() as u64 != VENDOR_BYTES || archive::digest(&bytes) != ARCHIVE_SHA {
        return Err(io::Error::other(
            "Expected the pinned Gyan FFmpeg 9.1 essentials ZIP",
        ));
    }
    let mut zip = ZipArchive::new(Cursor::new(bytes))?;
    // Map three known entries to fixed names. Never extract a caller-supplied path.
    for (inner, dest) in [
        ("bin/ffmpeg.exe", EXTRAS[0]),
        ("LICENSE", EXTRAS[1]),
        ("README.txt", EXTRAS[2]),
    ] {
        let entry = zip.by_name(&format!("{VENDOR}/{inner}"))?;
        if !entry.is_file() || entry.is_symlink() || entry.size() > 112 * 1024 * 1024 {
            return Err(invalid());
        }
        let mut bytes = Vec::new();
        entry.take(112 * 1024 * 1024 + 1).read_to_end(&mut bytes)?;
        match inner {
            "bin/ffmpeg.exe" if archive::digest(&bytes) == ENCODER_SHA => {}
            "LICENSE" if String::from_utf8_lossy(&bytes).contains("Version 3, 29 June 2007") => {}
            "README.txt" if String::from_utf8_lossy(&bytes).contains("License: GPL v3") => {}
            _ => return Err(invalid()),
        }
        fs::write(stage.join(dest), bytes)?;
    }
    fs::write(
        stage.join(EXTRAS[3]),
        format!(
            "{TEST} Local evaluation only. Do not redistribute or submit to the Store.\n\
        SnapperDrop {VERSION} launches the separate FFmpeg 9.1 essentials program from Gyan.\n\
        No additional installation is needed. SNAPPERDROP_FFMPEG overrides this copy.\n\
        License: GPL version 3. See FFmpeg-GPLv3.txt and FFmpeg-README.txt.\n\
        Vendor: https://www.gyan.dev/ffmpeg/builds/\n\
        Original archive SHA-256: {ARCHIVE_SHA}\nFFmpeg executable SHA-256: {ENCODER_SHA}\n\
        The corresponding-source package has not been verified for public distribution.\n\n\
        로컬 시험 전용입니다. 외부 재배포 및 Store 제출용이 아닙니다.\n\
        FFmpeg가 포함돼 있습니다. 별도 설치 없이 녹화를 시험하세요.\n\
        SNAPPERDROP_FFMPEG 환경 변수를 설정했다면 해당 파일을 먼저 사용합니다.\n"
        ),
    )
}

pub(crate) fn bundle(input: &Path, msix: bool) -> Result<()> {
    let dir = Path::new("artifacts/candidates")
        .join(VERSION)
        .join(Channel::WINDOWS.id);
    let name = "SnapperDrop-Windows-x64.zip";
    let candidate = read_limited(&dir.join(name), archive::MAX_SIZE as u64)?;
    let checksum = read_limited(&dir.join("SHA256SUMS.txt"), 2048)?;
    if checksum != format!("{}  {name}\n", archive::digest(&candidate)).as_bytes() {
        return Err(io::Error::other("Candidate checksum mismatch"));
    }
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    windows_zip::inspect(&candidate, true, |name, bytes| {
        fs::write(root.join(name), bytes)
    })?;
    vendor_files(input, root)?;
    let mut notices = fs::OpenOptions::new()
        .append(true)
        .open(root.join(NOTICE))?;
    writeln!(
        notices,
        "\nFFmpeg 9.1 essentials (GPLv3) - see MEDIA.txt, FFmpeg-GPLv3.txt and FFmpeg-README.txt."
    )?;
    drop(notices);
    if msix {
        return msix::media_candidate(root);
    }
    let intro = fs::read_to_string(root.join(GUIDE))?;
    fs::write(
        root.join(GUIDE),
        format!("{TEST} FFmpeg included. See MEDIA.txt before use.\r\n{intro}"),
    )?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in FILES.into_iter().chain(EXTRAS.iter().copied()) {
        zip.start_file(
            name,
            SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .compression_level(Some(1)),
        )?;
        io::copy(&mut fs::File::open(root.join(name))?, &mut zip)?;
    }
    let output = zip.finish()?.into_inner();
    let mut check = ZipArchive::new(Cursor::new(&output))?;
    if check.len() != FILES.len() + EXTRAS.len() {
        return Err(invalid());
    }
    for name in FILES.into_iter().chain(EXTRAS.iter().copied()) {
        let mut unpacked = Vec::new();
        check.by_name(name)?.read_to_end(&mut unpacked)?;
        if unpacked != fs::read(root.join(name))? {
            return Err(invalid());
        }
    }
    eprintln!("Internal media candidate only. Not an update or release asset.");
    pack::publish(
        true,
        "windows-media-x64",
        "SnapperDrop-Media-Windows-x64.zip",
        &output,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_unpinned_vendor_before_writing_files() {
        let dir = tempfile::tempdir().unwrap();
        let zip = dir.path().join("unknown.zip");
        fs::write(&zip, b"not a vendor archive").unwrap();
        assert!(vendor_files(&zip, dir.path()).is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn media_cannot_become_a_store_build() {
        let valid = serde_json::json!({
            "Name":"Sample.App", "Publisher":"CN=Example",
            "PublisherDisplayName":"Example", "Version":"1.2.3.0"
        });
        let id = serde_json::from_value(valid).unwrap();
        let root = tempfile::tempdir().unwrap();
        let err = msix::package_files(root.path(), Some(&id), true).unwrap_err();
        assert_eq!(
            err.to_string(),
            "Media builds must use a local test identity"
        );
    }
}
