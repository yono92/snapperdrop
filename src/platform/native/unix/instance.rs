use super::{Action, Events, Signal};
use std::{
    fs::{self, File, OpenOptions},
    io,
    os::unix::{
        fs::{FileTypeExt, OpenOptionsExt},
        net::UnixDatagram,
    },
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub(super) struct Owner {
    _lock: File,
    path: PathBuf,
    worker: Option<thread::JoinHandle<()>>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::Release);
        if let Ok(sender) = UnixDatagram::unbound() {
            let _ = sender.set_nonblocking(true);
            let _ = sender.send_to(&[], &self.path);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        let _ = fs::remove_file(&self.path);
    }
}

pub(super) fn claim(root: &Path, first: Action, events: Events) -> io::Result<Option<Owner>> {
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(root.join("instance.lock"))?;
    let path = root.join("command.sock");
    match lock.try_lock() {
        Ok(()) => {}
        Err(fs::TryLockError::Error(e)) => return Err(e),
        Err(fs::TryLockError::WouldBlock) => {
            let socket = UnixDatagram::unbound()?;
            socket.set_write_timeout(Some(Duration::from_millis(200)))?;
            let byte = match first {
                Action::Capture => b'C',
                Action::Recent => b'R',
            };
            for _ in 0..50 {
                match socket.send_to(&[byte], &path) {
                    Ok(1) => return Ok(None),
                    Err(e)
                        if matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused) =>
                    {
                        thread::sleep(Duration::from_millis(20))
                    }
                    _ => break,
                }
            }
            return Err(io::ErrorKind::ConnectionRefused.into());
        }
    }
    if path.symlink_metadata().is_ok_and(|m| m.file_type().is_socket()) {
        fs::remove_file(&path)?;
    }
    let socket = UnixDatagram::bind(&path)?;
    socket.set_read_timeout(Some(Duration::from_secs(1)))?;
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let done = stop.clone();
    let worker = thread::Builder::new().name("snapper-launch".into()).spawn(move || {
        let mut data = [0; 2];
        while !done.load(std::sync::atomic::Ordering::Acquire) {
            let action = match socket.recv(&mut data) {
                Ok(1) if data[0] == b'C' => Action::Capture,
                Ok(1) if data[0] == b'R' => Action::Recent,
                Ok(_) => continue,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
                    ) =>
                {
                    continue
                }
                Err(_) => {
                    let _ = events.unbounded_send(Signal::Disconnected);
                    break;
                }
            };
            if events.unbounded_send(Signal::Invoke(action)).is_err() {
                break;
            }
        }
    })?;
    Ok(Some(Owner { _lock: lock, path, worker: Some(worker), stop }))
}

#[test]
fn second_launch_is_forwarded_and_invalid_datagrams_are_ignored() {
    let root = tempfile::tempdir().unwrap();
    let (tx, mut rx) = iced::futures::channel::mpsc::unbounded();
    let primary = claim(root.path(), Action::Recent, tx.clone()).unwrap().unwrap();
    let socket = UnixDatagram::unbound().unwrap();
    for payload in [b"Capture".as_slice(), b"Q", b""] {
        socket.send_to(payload, &primary.path).unwrap();
    }
    for action in [Action::Capture, Action::Recent] {
        assert!(claim(root.path(), action, tx.clone()).unwrap().is_none());
        let result = (0..100).find_map(|_| {
            thread::sleep(Duration::from_millis(5));
            rx.try_recv().ok()
        });
        assert!(matches!(result, Some(Signal::Invoke(found)) if found == action));
    }
    drop(primary);
    assert!(claim(root.path(), Action::Recent, tx).unwrap().is_some());
}
