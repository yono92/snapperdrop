//! Local transport only. One desktop instance owns this endpoint.
#[cfg(unix)]
pub(super) use unix::*;
#[cfg(windows)]
pub(super) use win::*;

#[cfg(windows)]
mod win {
    use std::{
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr,
    };
    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer, ServerOptions};
    use windows_sys::Win32::{
        Foundation::HANDLE,
        Security::{GetTokenInformation, TokenStatistics, TOKEN_QUERY, TOKEN_STATISTICS},
        System::{
            Pipes::{GetNamedPipeClientProcessId, GetNamedPipeServerProcessId},
            Threading::{
                GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };

    fn logon(process: HANDLE) -> io::Result<u64> {
        let mut token = ptr::null_mut();
        let mut stats = TOKEN_STATISTICS::default();
        let mut size = 0;
        // SAFETY: process is a live process handle. The token belongs to this call and
        // the fixed-size result buffer remains valid until GetTokenInformation returns.
        unsafe {
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return Err(io::Error::last_os_error());
            }
            let token = OwnedHandle::from_raw_handle(token);
            if GetTokenInformation(
                token.as_raw_handle(),
                TokenStatistics,
                ptr::from_mut(&mut stats).cast(),
                size_of::<TOKEN_STATISTICS>() as u32,
                &mut size,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let id = stats.AuthenticationId;
        Ok(((id.HighPart as u64) << 32) | id.LowPart as u64)
    }

    fn current() -> io::Result<u64> {
        // SAFETY: GetCurrentProcess returns a borrowed pseudo-handle.
        logon(unsafe { GetCurrentProcess() })
    }

    fn name() -> io::Result<String> {
        let mut name = format!(r"\\.\pipe\SnapperDrop.MCP.v1.{:016x}", current()?);
        if cfg!(test) {
            name.push_str(&format!(".test.{}", std::process::id()));
        }
        Ok(name)
    }

    fn check_peer(handle: HANDLE, client: bool) -> io::Result<()> {
        let mut pid = 0;
        // SAFETY: the pipe belongs to the open stream and pid points to a writable DWORD.
        let other = unsafe {
            let ok = if client {
                GetNamedPipeClientProcessId(handle, &mut pid)
            } else {
                GetNamedPipeServerProcessId(handle, &mut pid)
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return Err(io::Error::last_os_error());
            }
            OwnedHandle::from_raw_handle(p)
        };
        if logon(other.as_raw_handle())? != current()? {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(())
    }

    pub(crate) struct Listener(NamedPipeServer);
    impl Listener {
        pub(crate) fn bind() -> io::Result<Self> {
            ServerOptions::new()
                .first_pipe_instance(true)
                .reject_remote_clients(true)
                .max_instances(1)
                .create(name()?)
                .map(Self)
        }
        pub(crate) async fn accept(&mut self) -> io::Result<&mut NamedPipeServer> {
            self.0.connect().await?;
            check_peer(self.0.as_raw_handle(), true)?;
            Ok(&mut self.0)
        }
        pub(crate) fn reset(&mut self) {
            let _ = self.0.disconnect();
        }
    }

    pub(crate) async fn connect() -> io::Result<NamedPipeClient> {
        let pipe = ClientOptions::new().open(name()?)?;
        check_peer(pipe.as_raw_handle(), false)?;
        Ok(pipe)
    }
}

#[cfg(unix)]
mod unix {
    use std::{io, os::unix::fs::FileTypeExt, path::PathBuf};
    use tokio::net::{UnixListener, UnixStream};

    fn path() -> io::Result<PathBuf> {
        // base verifies ownership and mode 0700. The desktop already holds the instance lock.
        Ok(crate::platform::native::base()
            .map_err(|_| io::ErrorKind::PermissionDenied)?
            .join(if cfg!(test) {
                format!("mt-{}", std::process::id())
            } else {
                "mcp-v1.sock".into()
            }))
    }

    fn checked(stream: UnixStream) -> io::Result<UnixStream> {
        // SAFETY: geteuid reads the effective UID of this process.
        if stream.peer_cred()?.uid() != unsafe { libc::geteuid() } {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        Ok(stream)
    }

    pub(crate) struct Listener(UnixListener, PathBuf);
    impl Listener {
        pub(crate) fn bind() -> io::Result<Self> {
            let path = path()?;
            if path.symlink_metadata().is_ok_and(|m| m.file_type().is_socket()) {
                std::fs::remove_file(&path)?;
            }
            Ok(Self(UnixListener::bind(&path)?, path))
        }
        pub(crate) async fn accept(&mut self) -> io::Result<UnixStream> {
            checked(self.0.accept().await?.0)
        }
        pub(crate) fn reset(&mut self) {}
    }
    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.1);
        }
    }
    pub(crate) async fn connect() -> io::Result<UnixStream> {
        checked(UnixStream::connect(path()?).await?)
    }
}
