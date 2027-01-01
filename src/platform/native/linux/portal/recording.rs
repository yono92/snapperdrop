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
    let kind = match target {
        CaptureTarget::Screen => SourceType::MONITOR,
        CaptureTarget::Window => SourceType::WINDOW,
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
            Ok(image) => Ok(Some(image)),
            Err(channel::RecvTimeoutError::Timeout) => Ok(None),
            Err(_) => Err(Code::CaptureFailed),
        }
    });
    drop(stream);
    let _ = runtime.block_on(session.close());
    result
}
