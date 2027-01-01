//! Selection is local to one recording. Never trust a listed codec without a round trip.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Format {
    #[default]
    Mp4,
    WebM,
    Gif,
}
impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mp4 => "MP4",
            Self::WebM => "WebM",
            Self::Gif => "GIF",
        }
    }
    pub(super) fn mux(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::WebM => "webm",
            Self::Gif => "gif",
        }
    }
    pub(super) fn demux(self) -> &'static str {
        match self {
            Self::Mp4 => "mov",
            Self::WebM => "matroska",
            Self::Gif => "gif",
        }
    }
    pub(super) fn audio(self) -> &'static str {
        if self == Self::WebM {
            "libopus"
        } else {
            "aac"
        }
    }
    pub(super) fn software(self) -> &'static str {
        match self {
            Self::Mp4 => "libx264",
            Self::WebM => "libvpx-vp9",
            Self::Gif => "gif",
        }
    }
}
#[derive(Debug, Default, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Mode {
    #[default]
    Software,
    Auto,
    Hardware,
}

#[cfg(windows)]
const HARDWARE: &[&str] = &["h264_nvenc", "h264_qsv", "h264_amf"];
#[cfg(target_os = "macos")]
const HARDWARE: &[&str] = &["h264_videotoolbox"];
#[cfg(target_os = "linux")]
const HARDWARE: &[&str] = &["h264_vaapi", "h264_nvenc", "h264_qsv"];

fn inputs(cmd: &mut Command, codec: &str) {
    if codec == "h264_vaapi" {
        cmd.args(["-vaapi_device", "/dev/dri/renderD128"]);
    }
}
pub(super) fn raw(cmd: &mut Command, codec: &str, size: (u32, u32), fps: u32, quality: Rate) {
    inputs(cmd, codec);
    cmd.args(["-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{}x{}", size.0, size.1))
        .arg("-r")
        .arg(fps.to_string())
        .args(["-i", "pipe:0", "-an"]);
    configure(cmd, codec, quality);
}
pub(super) fn configure(cmd: &mut Command, codec: &str, q: Rate) {
    let pad = "pad=ceil(iw/2)*2:ceil(ih/2)*2:0:0:black";
    let filter = match codec {
        "h264_vaapi" => format!("{pad},format=nv12,hwupload"),
        "h264_nvenc" | "h264_qsv" | "h264_amf" | "h264_videotoolbox" => format!("{pad},format=nv12"),
        _ => format!("{pad},format=yuv420p"),
    };
    cmd.arg("-vf").arg(filter).args(["-c:v", codec, "-threads", "4"]);
    let rate = match q {
        Rate::Low => "2500k",
        Rate::Standard => "5500k",
        Rate::High => "10000k",
    };
    match codec {
        "libx264" => {
            cmd.args(["-preset", "veryfast", "-crf", q.crf()]);
        }
        "libvpx-vp9" => {
            cmd.args([
                "-deadline",
                "realtime",
                "-cpu-used",
                "6",
                "-row-mt",
                "1",
                "-b:v",
                "0",
                "-crf",
                match q {
                    Rate::Low => "40",
                    Rate::Standard => "31",
                    Rate::High => "22",
                },
            ]);
        }
        "h264_videotoolbox" => {
            cmd.args(["-allow_sw", "0", "-b:v", rate]);
        }
        _ => {
            cmd.args(["-b:v", rate]);
        }
    }
}
fn trial(dir: &Path, fmt: Format, codec: &str, opts: &Options) -> Result<(), Code> {
    let temp = staged(dir)?;
    let mut cmd = command()?;
    inputs(&mut cmd, codec);
    cmd.args(["-f", "lavfi", "-i"]).arg(format!(
        "color=c=green:s=640x360:r={},format=rgba",
        opts.rate.fps()
    ));
    if opts.microphone || opts.system {
        cmd.args([
            "-f",
            "lavfi",
            "-i",
            "anullsrc=r=48000:cl=stereo",
            "-c:a",
            fmt.audio(),
        ]);
    }
    configure(&mut cmd, codec, opts.quality);
    let mut process = Process(
        cmd.args(["-t", "0.2", "-f", fmt.mux(), "-y"])
            .arg(temp.path())
            .spawn()
            .map_err(|_| Code::VideoEncoder)?,
    );
    let start = std::time::Instant::now();
    loop {
        match process.0.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(None) if start.elapsed() < Duration::from_secs(6) => {
                std::thread::sleep(Duration::from_millis(20))
            }
            _ => return Err(Code::VideoEncoder),
        }
    }
    let png = thumbnail(temp.path(), Duration::ZERO, fmt)?;
    let frame = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
        .map_err(|_| Code::VideoEncoder)?
        .to_rgba8();
    let p = frame.get_pixel(frame.width() / 2, frame.height() / 2);
    if p[1] < 85 || p[0] > 40 || p[2] > 40 {
        return Err(Code::VideoEncoder);
    }
    Ok(())
}
fn select(
    opts: &Options,
    mut test: impl FnMut(&'static str) -> Result<(), Code>,
) -> Result<&'static str, Code> {
    let fmt = opts.format;
    if fmt == Format::Gif {
        return Err(Code::InvalidSelection);
    }
    if opts.mode != Mode::Software && fmt == Format::Mp4 {
        for &codec in HARDWARE {
            match test(codec) {
                Ok(()) => return Ok(codec),
                Err(Code::VideoEncoder) => {}
                Err(e) => return Err(e),
            }
        }
    }
    if opts.mode == Mode::Hardware {
        return Err(Code::VideoEncoder);
    }
    test(fmt.software())?;
    Ok(fmt.software())
}
pub(crate) fn probe(dir: &Path, opts: &Options) -> Result<&'static str, Code> {
    select(opts, |name| trial(dir, opts.format, name, opts))
}

#[test]
fn selection_never_silently_changes_explicit_modes() {
    let mut opts = Options {
        mode: Mode::Auto,
        ..Default::default()
    };
    assert_eq!(
        select(&opts, |c| if c == "libx264" {
            Ok(())
        } else {
            Err(Code::VideoEncoder)
        })
        .unwrap(),
        "libx264"
    );
    assert_eq!(select(&opts, |_| Ok(())).unwrap(), HARDWARE[0]);
    opts.mode = Mode::Hardware;
    assert!(select(&opts, |_| Err(Code::VideoEncoder)).is_err());
    opts.format = Format::WebM;
    assert!(select(&opts, |_| panic!()).is_err());
    opts.mode = Mode::Auto;
    assert_eq!(select(&opts, |_| Ok(())).unwrap(), "libvpx-vp9");
}
