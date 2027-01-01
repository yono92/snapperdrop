use super::{Code, Options, Rate};
use crate::storage::{cleanup, exports};
use image::RgbaImage;
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tempfile::NamedTempFile;

pub(super) mod audio;
pub(super) use audio::Audio;

fn executable() -> Option<PathBuf> {
    let name = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    let bundled = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join(name)));
    let path = std::env::var_os("PATH").unwrap_or_default();
    // Finder-launched apps often inherit a minimal PATH. Only probe the
    // usual absolute Homebrew locations after the user's explicit choices.
    #[cfg(target_os = "macos")]
    let extra = ["/opt/homebrew/bin/ffmpeg", "/usr/local/bin/ffmpeg"].map(PathBuf::from);
    #[cfg(not(target_os = "macos"))]
    let extra: [PathBuf; 0] = [];
    std::env::var_os("SNAPPERDROP_FFMPEG")
        .map(PathBuf::from)
        .into_iter()
        .chain(bundled)
        .chain(std::env::split_paths(&path).map(|p| p.join(name)))
        .chain(extra)
        .find(|p| p.is_absolute() && p.is_file())
}
pub(crate) fn available() -> bool {
    executable().is_some()
}
fn command() -> Result<Command, Code> {
    let mut cmd = Command::new(executable().ok_or(Code::VideoEncoder)?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.env_remove("FFREPORT")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-xerror"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

#[cfg(windows)]
pub(crate) fn space(dir: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0;
    // SAFETY: the directory is NUL-terminated and free is valid for the call.
    unsafe {
        windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            windows::core::PCWSTR(path.as_ptr()),
            Some(&mut free),
            None,
            None,
        )
        .is_ok()
            && free >= 64 * 1024 * 1024
    }
}
#[cfg(unix)]
pub(crate) fn space(dir: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: statvfs initializes the output on success.
    unsafe {
        let mut s = std::mem::zeroed();
        libc::statvfs(path.as_ptr(), &mut s) == 0
            && u128::from(s.f_bavail) * u128::from(s.f_frsize) >= 64 * 1024 * 1024
    }
}

pub(crate) struct Movie {
    pub path: PathBuf,
    stamp: cleanup::Stamp,
    pub poster: Vec<u8>,
    pub duration: Duration,
    pub interrupted: bool,
    pub dropped: bool,
    pub audio_late: bool,
    pub gif: bool,
    pub sound: bool,
}
impl Movie {
    pub fn bytes(&self) -> u64 {
        self.stamp.len
    }
    pub fn verify(&self) -> Result<(), Code> {
        if self.stamp.matches(&self.path) {
            Ok(())
        } else {
            Err(Code::FileUnavailable)
        }
    }
    pub fn delivery(&self) -> Result<(Vec<PathBuf>, Vec<u8>), Code> {
        self.verify()?;
        Ok((vec![self.path.clone()], self.poster.clone()))
    }
}

fn staged(dir: &Path) -> Result<NamedTempFile, Code> {
    if !cleanup::directory(dir) || !space(dir) {
        return Err(Code::StorageFailed);
    }
    tempfile::Builder::new()
        .prefix(".snapper-video-")
        .suffix(".partial")
        .tempfile_in(dir)
        .map_err(|_| Code::StorageFailed)
}

pub(crate) fn preflight(dir: &Path) -> Result<(), Code> {
    let temp = staged(dir)?;
    let mut cmd = command()?;
    cmd.args(["-f", "lavfi", "-i", "color=size=32x32:rate=1", "-frames:v", "1"]);
    encode(&mut cmd, Rate::Standard);
    run(cmd.args(["-f", "mp4", "-y"]).arg(temp.path()))?;
    thumbnail(temp.path(), Duration::ZERO, false).map(|_| ())
}

fn encode(cmd: &mut Command, quality: Rate) {
    cmd.args([
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        quality.crf(),
        "-pix_fmt",
        "yuv420p",
        "-threads",
        "4",
    ]);
}
fn run(cmd: &mut Command) -> Result<(), Code> {
    cmd.status()
        .ok()
        .filter(|s| s.success())
        .map(|_| ())
        .ok_or(Code::VideoEncoder)
}
fn input(path: &Path) -> Result<Command, Code> {
    let mut cmd = command()?;
    cmd.args(["-protocol_whitelist", "file", "-f", "mov", "-i"])
        .arg(path);
    Ok(cmd)
}
fn thumbnail(path: &Path, position: Duration, gif: bool) -> Result<Vec<u8>, Code> {
    let mut cmd = command()?;
    if !position.is_zero() {
        cmd.arg("-ss").arg(format!("{:.6}", position.as_secs_f64()));
    }
    let result = cmd
        .args([
            "-protocol_whitelist",
            "file",
            "-f",
            if gif { "gif" } else { "mov" },
            "-i",
        ])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-an",
            "-vf",
            "scale=640:360:force_original_aspect_ratio=decrease",
            "-c:v",
            "png",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .output()
        .map_err(|_| Code::VideoEncoder)?;
    if !result.status.success()
        || image::load_from_memory_with_format(&result.stdout, image::ImageFormat::Png).is_err()
    {
        return Err(Code::VideoEncoder);
    }
    Ok(result.stdout)
}
pub(crate) fn preview(movie: &Movie, pos: Duration) -> Result<Vec<u8>, Code> {
    movie.verify()?;
    let png = thumbnail(&movie.path, pos, movie.gif)?;
    movie.verify()?;
    Ok(png)
}

fn publish(
    temp: NamedTempFile,
    duration: Duration,
    gif: bool,
    sound: bool,
    interrupted: bool,
    dropped: bool,
    audio_late: bool,
) -> Result<Arc<Movie>, Code> {
    let poster = thumbnail(temp.path(), Duration::ZERO, gif)?;
    if !gif && duration > Duration::from_millis(200) {
        thumbnail(temp.path(), duration - Duration::from_millis(200), false)?;
    }
    let path = exports::publish(temp, if gif { "gif" } else { "mp4" })?;
    let stamp = cleanup::regular(&path)
        .and_then(cleanup::Stamp::read)
        .ok_or(Code::StorageFailed)?;
    Ok(Arc::new(Movie {
        path,
        stamp,
        poster,
        duration,
        interrupted,
        dropped,
        audio_late,
        gif,
        sound,
    }))
}

// Reap the encoder on every error, even a failed write or a closed picker.
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub(super) struct Encoder {
    process: Process,
    file: NamedTempFile,
    pub size: (u32, u32),
    fps: u32,
    written: u64,
    previous: Option<RgbaImage>,
}

impl Encoder {
    pub fn start(dir: &Path, size: (u32, u32), options: &Options) -> Result<Self, Code> {
        let (w, h) = size;
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 9_000_000 {
            return Err(Code::InvalidSelection);
        }
        let file = staged(dir)?;
        let fps = options.rate.fps();
        let mut cmd = command()?;
        cmd.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
            .arg(format!("{w}x{h}"))
            .arg("-r")
            .arg(fps.to_string())
            .args([
                "-i",
                "pipe:0",
                "-an",
                "-vf",
                "pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0:black",
            ]);
        encode(&mut cmd, options.quality);
        let child = cmd
            .args(["-f", "mp4", "-y"])
            .arg(file.path())
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| Code::VideoEncoder)?;
        Ok(Self {
            process: Process(child),
            file,
            size,
            fps,
            written: 0,
            previous: None,
        })
    }
    // A single retained frame bounds memory independently of recording length.
    pub(super) fn fill(&mut self, until: u64) -> Result<(), Code> {
        let pipe = self.process.0.stdin.as_mut().ok_or(Code::VideoEncoder)?;
        let pixels = self.previous.as_ref().ok_or(Code::CaptureFailed)?;
        while self.written < until {
            pipe.write_all(pixels.as_raw()).map_err(|_| Code::VideoEncoder)?;
            self.written += 1;
        }
        Ok(())
    }
    pub fn push(&mut self, slot: u64, frame: RgbaImage) -> Result<(), Code> {
        if self.previous.is_some() {
            self.fill(slot)?;
        }
        self.previous = Some(frame);
        self.fill(slot + 1)
    }
    pub fn finish(
        mut self,
        count: u64,
        interrupted: bool,
        dropped: bool,
        audio: Audio,
    ) -> Result<Arc<Movie>, Code> {
        let max = self.written + u64::from(self.fps) * 3;
        self.fill(count.min(max))?;
        drop(self.process.0.stdin.take());
        if !self.process.0.wait().is_ok_and(|s| s.success()) {
            return Err(Code::VideoEncoder);
        }
        let duration = Duration::from_secs_f64(self.written as f64 / f64::from(self.fps));
        let mut audio = audio;
        audio.check_length(duration)?;
        let late = audio.late;
        let (file, sound) = audio.mux(self.file, duration)?;
        publish(
            file,
            duration,
            false,
            sound,
            interrupted || count > max,
            dropped,
            late,
        )
    }
}

pub(crate) fn edit(
    movie: &Movie,
    start: Duration,
    end: Duration,
    gif: bool,
    quality: Rate,
) -> Result<Arc<Movie>, Code> {
    movie.verify()?;
    if movie.gif || end > movie.duration || end <= start || gif && end - start > Duration::from_secs(30) {
        return Err(Code::InvalidSelection);
    }
    let temp = staged(movie.path.parent().ok_or(Code::StorageFailed)?)?;
    let mut cmd = input(&movie.path)?;
    cmd.arg("-ss")
        .arg(format!("{:.6}", start.as_secs_f64()))
        .arg("-t")
        .arg(format!("{:.6}", (end - start).as_secs_f64()))
        .args(["-map_metadata", "-1", "-map_chapters", "-1"]);
    if gif {
        cmd.args([
            "-an",
            "-vf",
            "fps=12,scale=w='min(1280,iw)':h='min(720,ih)':force_original_aspect_ratio=decrease",
            "-f",
            "gif",
        ]);
    } else {
        encode(&mut cmd, quality);
        cmd.args(["-c:a", "aac", "-f", "mp4"]);
    }
    run(cmd.arg("-y").arg(temp.path()))?;
    movie.verify()?;
    publish(
        temp,
        end - start,
        gif,
        !gif && movie.sound,
        false,
        false,
        !gif && movie.audio_late,
    )
}

pub(crate) struct Review {
    pub frames: Vec<(u32, Vec<u8>)>,
    pub sound: bool,
    pub clip: Option<Movie>,
    bytes: Option<Vec<u8>>,
    _owner: Option<NamedTempFile>,
}
impl Review {
    pub fn payload(&self) -> Vec<Vec<u8>> {
        if let Some(bytes) = &self.bytes {
            return vec![bytes.clone()];
        }
        self.frames
            .iter()
            .map(|(ms, png)| {
                let mut item = b"SDVF".to_vec();
                item.extend_from_slice(&ms.to_be_bytes());
                item.extend_from_slice(png);
                item
            })
            .collect()
    }
    pub fn size(&self) -> usize {
        self.bytes
            .as_ref()
            .map_or_else(|| self.frames.iter().map(|(_, b)| b.len() + 8).sum(), Vec::len)
    }
}
pub(crate) fn share(movie: &Movie, from: u32, to: u32, clip: bool, sound: bool) -> Result<Arc<Review>, Code> {
    use crate::mcp::LIMIT_BYTES;
    if movie.gif || to <= from || u128::from(to) > movie.duration.as_millis() {
        return Err(Code::InvalidSelection);
    }
    movie.verify()?;
    let sound = clip && sound && movie.sound;
    let mut review = Review {
        frames: vec![],
        clip: None,
        sound,
        bytes: None,
        _owner: None,
    };
    let elapsed = Duration::from_millis(u64::from(to - from));
    let time = |ms: u32| Duration::from_millis(u64::from(ms));
    if clip {
        let file = tempfile::Builder::new()
            .suffix(".mp4")
            .tempfile()
            .map_err(|_| Code::StorageFailed)?;
        let mut cmd = input(&movie.path)?;
        cmd.arg("-ss")
            .arg(format!("{:.3}", time(from).as_secs_f64()))
            .arg("-t")
            .arg(format!("{:.3}", elapsed.as_secs_f64()))
            .args(["-map_metadata", "-1", "-map_chapters", "-1", "-map", "0:v:0"]);
        if sound {
            cmd.args(["-map", "0:a:0", "-c:a", "aac"]);
        } else {
            cmd.arg("-an");
        }
        encode(&mut cmd, Rate::Standard);
        run(cmd.args(["-fs", "9000000", "-f", "mp4", "-y"]).arg(file.path()))?;
        let stamp = cleanup::regular(file.path())
            .and_then(cleanup::Stamp::read)
            .ok_or(Code::FileUnavailable)?;
        if stamp.len > LIMIT_BYTES as u64 {
            return Err(Code::CompositionTooLarge);
        }
        let bytes = std::fs::read(file.path()).map_err(|_| Code::FileUnavailable)?;
        if bytes.len() < 8 || bytes.len() > LIMIT_BYTES || !stamp.matches(file.path()) {
            return Err(Code::FileUnavailable);
        }
        let poster = thumbnail(file.path(), Duration::ZERO, false)?;
        review.clip = Some(Movie {
            path: file.path().into(),
            stamp,
            poster,
            duration: elapsed,
            interrupted: false,
            dropped: false,
            audio_late: sound && movie.audio_late,
            gif: false,
            sound,
        });
        review.bytes = Some(bytes);
        review._owner = Some(file);
    }
    let count = if clip { 3 } else { 5 };
    for i in 0..count {
        let ms = from + ((u64::from(to - from) * i) / count) as u32;
        if review.frames.last().is_some_and(|(last, _)| *last == ms) {
            continue;
        }
        let pixels = if let Some(selected) = &review.clip {
            preview(selected, time(ms - from))?
        } else {
            preview(movie, time(ms))?
        };
        review.frames.push((ms, pixels));
        if review.size() > LIMIT_BYTES {
            return Err(Code::CompositionTooLarge);
        }
    }
    movie.verify()?;
    Ok(Arc::new(review))
}

pub(crate) fn play(movie: &Movie) -> Result<(), Code> {
    movie.verify()?;
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::Win32::UI::Shell::ShellExecuteW;
        let path: Vec<u16> = movie.path.as_os_str().encode_wide().chain(Some(0)).collect();
        // SAFETY: open a verified app export using the user's default player.
        let result = unsafe {
            ShellExecuteW(
                None,
                windows::core::w!("open"),
                windows::core::PCWSTR(path.as_ptr()),
                None,
                None,
                windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            )
        };
        if result.0 as usize <= 32 {
            return Err(Code::FileUnavailable);
        }
    }
    #[cfg(unix)]
    {
        let mut c = Command::new(if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        });
        c.arg(&movie.path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut child = c.spawn().map_err(|_| Code::FileUnavailable)?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    Ok(())
}
