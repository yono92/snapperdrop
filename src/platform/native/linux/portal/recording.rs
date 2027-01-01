//! Explicit single-source ScreenCast portal. No desktop screenshot fallback.
use super::*;
use crate::storage::video::{Movie, Session};
use ashpd::desktop::{
    screencast::{CursorMode, Screencast, SelectSourcesOptions, SourceType},
    PersistMode,
};
use image::RgbaImage;
use std::{
    io::Read,
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, Command, Stdio},
    sync::{mpsc as channel, Arc},
    time::Duration,
};

struct Stream {
    child: Child,
    rx: channel::Receiver<RgbaImage>,
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn png(input: &mut impl Read) -> Option<RgbaImage> {
    let mut head = [0; 8];
    input.read_exact(&mut head).ok()?;
    if head != *b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let mut bytes = head.to_vec();
    loop {
        input.read_exact(&mut head).ok()?;
        let len = u32::from_be_bytes(head[..4].try_into().ok()?) as usize;
        if bytes.len() + len + 12 > 40 * 1024 * 1024 {
            return None;
        }
        bytes.extend_from_slice(&head);
        let offset = bytes.len();
        bytes.resize(offset + len + 4, 0);
        input.read_exact(&mut bytes[offset..]).ok()?;
        if offset == 16 {
            if len != 13 || &head[4..] != b"IHDR" {
                return None;
            }
            let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
            let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
            if u64::from(w) * u64::from(h) > 9_000_000 {
                return None;
            }
        }
        if &head[4..] == b"IEND" {
            break;
        }
    }
    Some(
        image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)
            .ok()?
            .into_rgba8(),
    )
}
impl Stream {
    fn open(remote: std::os::fd::OwnedFd, node: u32) -> Result<Self, Code> {
        let fd = remote.as_raw_fd();
        let mut cmd = Command::new("gst-launch-1.0");
        cmd.args([
            "--no-fault", // Exit on plugin failure instead of waiting for a debugger.
            "-q",
            "pipewiresrc",
            &format!("fd={fd}"),
            &format!("path={node}"),
            "!",
            "videoconvert",
            "!",
            "video/x-raw,format=RGBA",
            "!",
            "pngenc",
            "compression-level=1",
            "!",
            "fdsink",
            "fd=1",
            "sync=false",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        // SAFETY: pass just this portal FD across exec. fcntl is async-signal-safe.
        unsafe {
            cmd.pre_exec(move || {
                if libc::fcntl(fd, libc::F_SETFD, 0) == -1 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        Self::from_pipeline(&mut cmd)
    }

    fn from_pipeline(cmd: &mut Command) -> Result<Self, Code> {
        let mut child = cmd.spawn().map_err(|_| Code::AreaUnavailable)?;
        let mut pipe = child.stdout.take().unwrap();
        let (tx, rx) = channel::sync_channel(1);
        let stream = Self { child, rx };
        std::thread::Builder::new()
            .spawn(move || {
                while let Some(frame) = png(&mut pipe) {
                    if let Err(channel::TrySendError::Disconnected(_)) = tx.try_send(frame) {
                        break;
                    }
                }
            })
            .map_err(|_| Code::CaptureFailed)?;
        Ok(stream)
    }
}

pub(crate) fn video(
    _: crate::i18n::Language,
    target: CaptureTarget,
    rec: &Session,
    dir: &std::path::Path,
) -> Result<Arc<Movie>, Code> {
    let crop = rec.options.crop;
    let kind = match (target, crop) {
        (CaptureTarget::Screen, None) => SourceType::MONITOR,
        (CaptureTarget::Window, None) => SourceType::WINDOW,
        (CaptureTarget::Area, Some(margins)) if valid(margins) => SourceType::MONITOR,
        _ => return Err(Code::AreaUnavailable),
    };
    let runtime = super::super::runtime()?;
    let (portal, session, node) = runtime.block_on(async {
        // Avoid reusing a connection owned by a previous, already dropped worker.
        let bus = ashpd::zbus::Connection::session()
            .await
            .map_err(|_| Code::AreaUnavailable)?;
        let capability = |error| match fault(error) {
            Code::PermissionDenied => Code::PermissionDenied,
            Code::Cancelled => Code::Cancelled,
            _ => Code::AreaUnavailable,
        };
        let portal = Screencast::with_connection(bus).await.map_err(capability)?;
        if !portal
            .available_source_types()
            .await
            .map_err(capability)?
            .contains(kind)
        {
            return Err(Code::AreaUnavailable);
        }
        if rec.options.cursor
            && !portal
                .available_cursor_modes()
                .await
                .map_err(capability)?
                .contains(CursorMode::EMBEDDED)
        {
            return Err(Code::AreaUnavailable);
        }
        let session = portal.create_session(Default::default()).await.map_err(fault)?;
        portal
            .select_sources(
                &session,
                SelectSourcesOptions::default()
                    .set_sources(kind)
                    .set_multiple(false)
                    .set_cursor_mode(rec.options.cursor.then_some(CursorMode::EMBEDDED))
                    .set_persist_mode(PersistMode::DoNot),
            )
            .await
            .map_err(fault)?
            .response()
            .map_err(fault)?;
        let selected = portal
            .start(&session, None, Default::default())
            .await
            .map_err(fault)?
            .response()
            .map_err(fault)?;
        let [source] = selected.streams() else {
            return Err(Code::InvalidSelection);
        };
        if source.source_type() != Some(kind) {
            return Err(Code::InvalidSelection);
        }
        Ok((portal, session, source.pipe_wire_node_id()))
    })?;
    let mut stream: Option<Stream> = None;
    let mut dimensions = None;
    let result = rec.capture(dir, |live| {
        if !live {
            stream = None;
            return Ok(None);
        }
        if stream.is_none() {
            let remote = runtime
                .block_on(portal.open_pipe_wire_remote(&session, Default::default()))
                .map_err(fault)?;
            stream = Some(Stream::open(remote, node)?);
        }
        match stream
            .as_ref()
            .unwrap()
            .rx
            .recv_timeout(Duration::from_millis(40))
        {
            Ok(image) => {
                // A new size after resume must never move the approved crop.
                if *dimensions.get_or_insert(image.dimensions()) != image.dimensions() {
                    return Err(Code::DisplayChanged);
                }
                crop_frame(image, crop).map(Some)
            }
            Err(channel::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(Code::CaptureFailed),
        }
    });
    drop(stream);
    let _ = runtime.block_on(session.close());
    result
}

// Insets in percent: left, top, right, bottom. Always round inward.
// Reject an invalid area before any frame can reach the encoder.
fn valid(m: [u8; 4]) -> bool {
    m != [0; 4] && u16::from(m[0]) + u16::from(m[2]) <= 95 && u16::from(m[1]) + u16::from(m[3]) <= 95
}
fn crop_frame(frame: RgbaImage, margins: Option<[u8; 4]>) -> Result<RgbaImage, Code> {
    let Some(m) = margins else { return Ok(frame) };
    if !valid(m) {
        return Err(Code::InvalidSelection);
    }
    let (w, h) = frame.dimensions();
    let edge = |n: u32, pct: u8| (u64::from(n) * u64::from(pct)).div_ceil(100) as u32;
    let x = edge(w, m[0]);
    let y = edge(h, m[1]);
    let width = w.saturating_sub(x + edge(w, m[2]));
    let height = h.saturating_sub(y + edge(h, m[3]));
    if width < 2 || height < 2 {
        return Err(Code::InvalidSelection);
    }
    Ok(image::imageops::crop_imm(&frame, x, y, width, height).to_image())
}

#[test]
fn wayland_crop_rounds_inward_and_never_falls_back_to_full_screen() {
    let img = RgbaImage::from_fn(101, 53, |x, y| image::Rgba([x as u8, y as u8, 1, 255]));
    let out = crop_frame(img.clone(), Some([10, 20, 5, 10])).unwrap();
    assert_eq!(out.dimensions(), (84, 36));
    assert_eq!(out.get_pixel(0, 0).0, [11, 11, 1, 255]);
    assert_eq!(out.get_pixel(83, 35).0, [94, 46, 1, 255]);
    for edges in [[0; 4], [95, 0, 1, 0], [0, 50, 0, 50], [255; 4]] {
        assert!(crop_frame(img.clone(), Some(edges)).is_err());
    }
    assert!(crop_frame(RgbaImage::new(2, 2), Some([10; 4])).is_err());
    assert_eq!(crop_frame(img.clone(), None).unwrap(), img);
}

#[test]
#[ignore = "Uses GStreamer videotestsrc only, never a screen or audio source"]
fn wayland_synthetic_png_crop_and_resume() {
    use crate::storage::video::{self, Options, Stage};
    use std::thread::{sleep, spawn};
    let out = tempfile::tempdir().unwrap();
    let session = Session::new(
        78,
        Options {
            crop: Some([10; 4]),
            ..Default::default()
        },
    );
    let ctl = session.clone();
    let controller = spawn(move || {
        while ctl.stage() == Stage::Selecting {
            sleep(Duration::from_millis(10));
        }
        assert!(ctl.change(Stage::Live));
        sleep(Duration::from_secs(2));
        assert!(ctl.change(Stage::Paused));
        sleep(Duration::from_millis(600));
        assert!(ctl.change(Stage::Live));
        sleep(Duration::from_secs(2));
        ctl.stop();
    });
    let mut stream = None;
    let mut starts = 0;
    let movie = session
        .capture(out.path(), |live| {
            if !live {
                stream = None;
                return Ok(None);
            }
            if stream.is_none() {
                let mut cmd = Command::new("gst-launch-1.0");
                cmd.args([
                    "-q",
                    "videotestsrc",
                    "is-live=true",
                    if starts == 0 {
                        "pattern=green"
                    } else {
                        "pattern=blue"
                    },
                    "!",
                    "video/x-raw,width=400,height=240,framerate=30/1",
                    "!",
                    "videoconvert",
                    "!",
                    "video/x-raw,format=RGBA",
                    "!",
                    "pngenc",
                    "compression-level=1",
                    "!",
                    "fdsink",
                    "fd=1",
                    "sync=false",
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::piped());
                stream = Some(Stream::from_pipeline(&mut cmd)?);
                starts += 1;
            }
            match stream
                .as_ref()
                .unwrap()
                .rx
                .recv_timeout(Duration::from_millis(40))
            {
                Ok(frame) => {
                    let frame = crop_frame(frame, session.options.crop)?;
                    assert_eq!(frame.dimensions(), (320, 192));
                    Ok(Some(frame))
                }
                Err(channel::RecvTimeoutError::Timeout) => Ok(None),
                Err(_) => Err(Code::CaptureFailed),
            }
        })
        .unwrap();
    controller.join().unwrap();
    assert!(!movie.interrupted && !movie.sound);
    assert_eq!(starts, 2);
    assert!((movie.duration.as_secs_f64() - 4.).abs() < 0.2);
    for (second, channel) in [(1, 1), (3, 2)] {
        let bytes = video::preview(&movie, Duration::from_secs(second)).unwrap();
        let img = image::load_from_memory(&bytes).unwrap().into_rgb8();
        assert!((img.width() as f32 / img.height() as f32 - 320. / 192.).abs() < 0.01);
        assert!(img.get_pixel(img.width() / 2, img.height() / 2)[channel] > 210);
    }
}

#[test]
#[ignore = "The private single-source graph in scripts/test-pipewire.sh"]
fn wayland_private_pipewire_fd() {
    use std::os::unix::{fs::PermissionsExt, net::UnixStream};
    let Ok(dir) = std::env::var("SNAPPERDROP_PIPEWIRE_LAB") else {
        return;
    };
    let root = std::path::Path::new(&dir).canonicalize().unwrap();
    assert_eq!(root.parent(), Some(std::path::Path::new("/tmp")));
    assert!(root
        .file_name()
        .unwrap()
        .to_string_lossy()
        .starts_with("snapperdrop-pw."));
    assert_eq!(root.metadata().unwrap().permissions().mode() & 0o077, 0);
    assert_eq!(std::env::var("PIPEWIRE_RUNTIME_DIR").unwrap(), dir);
    let node = std::env::var("SNAPPERDROP_PIPEWIRE_NODE")
        .unwrap()
        .parse()
        .unwrap();
    // A new socket to the same isolated video node on each side of a pause.
    for pass in 1..=2 {
        let socket = UnixStream::connect(root.join("pipewire-0")).unwrap();
        let stream = Stream::open(socket.into(), node).unwrap();
        for _ in 0..5 {
            let frame = stream.rx.recv_timeout(Duration::from_secs(4)).unwrap();
            assert_eq!(frame.dimensions(), (400, 240));
            let area = crop_frame(frame, Some([10; 4])).unwrap();
            assert_eq!(area.dimensions(), (320, 192));
            assert!(area.pixels().all(|p| p[0] < 8 && p[1] > 245 && p[2] < 8));
        }
        eprintln!("PipeWire pass {pass} verified five cropped green frames");
    }
}
