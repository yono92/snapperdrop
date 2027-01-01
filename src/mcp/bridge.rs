use super::{endpoint, Failure, Reply, Tool, LIMIT_BYTES, RESPONSE_TIMEOUT};
use iced::futures::{channel::mpsc, SinkExt, Stream};
use std::{
    io,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::oneshot,
    time::timeout,
};

static NEXT: AtomicU64 = AtomicU64::new(1);
const IO_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone)]
pub(crate) struct Request {
    pub id: u64,
    pub tool: Tool,
    deadline: Instant,
    reply: Arc<Mutex<Option<oneshot::Sender<Reply>>>>,
}

impl Request {
    pub(crate) fn new(tool: Tool) -> (Self, oneshot::Receiver<Reply>) {
        let (tx, rx) = oneshot::channel();
        (
            Self {
                id: NEXT.fetch_add(1, Ordering::Relaxed),
                tool,
                deadline: Instant::now() + RESPONSE_TIMEOUT,
                reply: Arc::new(Mutex::new(Some(tx))),
            },
            rx,
        )
    }

    pub fn live(&self, now: Instant) -> bool {
        now < self.deadline
            && self
                .reply
                .lock()
                .is_ok_and(|s| s.as_ref().is_some_and(|tx| !tx.is_closed()))
    }

    pub fn respond(&self, value: Reply) -> bool {
        let Some(tx) = self.reply.lock().ok().and_then(|mut s| s.take()) else {
            return false;
        };
        if Instant::now() >= self.deadline {
            return false;
        }
        tx.send(value).is_ok()
    }
}

// v1 request is a single operation byte. Reply starts with a count or a high-bit
// error code. Each media item is length-prefixed. An ACK keeps Windows from discarding
// pending pipe writes on disconnect. No path, title or caller-supplied text crosses.
pub(super) async fn exchange(mut pipe: impl AsyncRead + AsyncWrite + Unpin, tool: Tool) -> io::Result<Reply> {
    pipe.write_u8(tool as u8).await?;
    let header = pipe.read_u8().await?;
    let result = if header >= 128 {
        Err(Failure::ALL
            .get((header - 128) as usize)
            .copied()
            .unwrap_or(Failure::Unavailable))
    } else {
        let max = if matches!(tool, Tool::Group | Tool::Video) {
            crate::domain::LIMIT
        } else {
            1
        };
        if header == 0 || header as usize > max {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut budget = LIMIT_BYTES;
        let mut images = Vec::new();
        for _ in 0..header {
            let len = pipe.read_u32().await? as usize;
            if len > budget || len < 8 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            budget -= len;
            let mut png = vec![0; len];
            pipe.read_exact(&mut png).await?;
            // For the video operation only, allow either one MP4 or a sequence
            // of timestamped PNGs. A photo operation can never return a clip.
            let valid = if tool == Tool::Video {
                (header == 1 && png.get(4..8) == Some(b"ftyp"))
                    || (png.starts_with(b"SDVF") && png[8..].starts_with(b"\x89PNG\r\n\x1a\n"))
            } else {
                png.starts_with(b"\x89PNG\r\n\x1a\n")
            };
            if !valid {
                return Err(io::ErrorKind::InvalidData.into());
            }
            images.push(png);
        }
        Ok(images)
    };
    pipe.write_u8(0).await?;
    Ok(result)
}

pub(super) async fn call(tool: Tool) -> Reply {
    let pipe = endpoint::connect().await.map_err(|e| {
        if e.raw_os_error() == Some(231) {
            Failure::Busy
        } else {
            Failure::Offline
        }
    })?;
    exchange(pipe, tool).await.unwrap_or(Err(Failure::Unavailable))
}

pub(super) async fn serve(
    mut pipe: impl AsyncRead + AsyncWrite + Unpin,
    output: &mut mpsc::Sender<Result<Request, ()>>,
) -> io::Result<()> {
    let op = timeout(IO_TIMEOUT, pipe.read_u8()).await??;
    let tool = *Tool::ALL.get(op as usize).ok_or(io::ErrorKind::InvalidData)?;
    let (req, response) = Request::new(tool);
    output
        .send(Ok(req))
        .await
        .map_err(|_| io::ErrorKind::BrokenPipe)?;
    let answer = tokio::select! {
        biased;
        _ = pipe.read_u8() => return Ok(()),
        result = timeout(RESPONSE_TIMEOUT, response) => match result {
            Ok(Ok(r)) => r,
            Ok(Err(_)) => Err(Failure::Cancelled),
            Err(_) => Err(Failure::Expired)
        }
    };
    timeout(IO_TIMEOUT, async {
        match answer {
            Ok(images) => {
                pipe.write_u8(images.len() as u8).await?;
                for png in images {
                    pipe.write_u32(png.len() as u32).await?;
                    pipe.write_all(&png).await?;
                }
            }
            Err(e) => pipe.write_u8(128 + e as u8).await?,
        }
        pipe.read_u8().await?;
        Ok(())
    })
    .await?
}

pub(crate) fn listen() -> impl Stream<Item = Result<Request, ()>> {
    iced::stream::channel(1, async |mut output: mpsc::Sender<Result<Request, ()>>| {
        let Ok(mut listener) = endpoint::Listener::bind() else {
            let _ = output.send(Err(())).await;
            return;
        };
        loop {
            match listener.accept().await {
                Ok(stream) => {
                    let _ = serve(stream, &mut output).await;
                }
                Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
            }
            listener.reset();
        }
    })
}
