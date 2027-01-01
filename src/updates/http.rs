use super::{invalid, Result};
#[cfg(windows)]
use std::{
    ffi::c_void,
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows_sys::{core::w, Win32::Networking::WinHttp::*};

const ASSETS: &str = "release-assets.githubusercontent.com";

#[cfg(windows)]
struct Handle(*mut c_void);
#[cfg(windows)]
impl Handle {
    fn from(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}
#[cfg(windows)]
impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: Every WinHTTP handle has one owner and closes in reverse order.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn ok(success: i32) -> Result<()> {
    if success == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn asset_path(url: &str) -> Result<&str> {
    let path = url
        .strip_prefix("https://")
        .and_then(|s| s.strip_prefix(ASSETS))
        .filter(|p| {
            p.starts_with("/github-production-release-asset/1517558107/")
                && p.bytes().all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'#'))
        })
        .ok_or_else(invalid)?;
    Ok(path)
}

// Public GETs only. Never follow a redirect to an origin chosen by the response.
#[cfg(windows)]
pub(super) fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let deadline = Instant::now() + Duration::from_secs(120);
    // SAFETY: Calls are synchronous. Wide strings are NUL terminated and all buffer
    // sizes are expressed in bytes. No cookies, credentials or custom trust settings.
    unsafe {
        let session = Handle::from(WinHttpOpen(
            w!("SnapperDrop-Updates"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        ok(WinHttpSetTimeouts(session.0, 8000, 10000, 10000, 20000))?;
        let conn = Handle::from(WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0))?;
        let req = Handle::from(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            wide(path).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
        ))?;
        let disabled = WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS;
        ok(WinHttpSetOption(req.0, WINHTTP_OPTION_DISABLE_FEATURE, (&raw const disabled).cast(), 4))?;
        ok(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
        ok(WinHttpReceiveResponse(req.0, null_mut()))?;
        let mut code: u32 = 0;
        ok(WinHttpQueryHeaders(
            req.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut code).cast(),
            &mut 4,
            null_mut(),
        ))?;
        if host == "github.com" && matches!(code, 301 | 302 | 303 | 307 | 308) {
            let mut location = vec![0u16; 8192];
            let mut len = (location.len() * 2) as u32;
            ok(WinHttpQueryHeaders(
                req.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                location.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
            ))?;
            let url = String::from_utf16(&location[..len as usize / 2]).map_err(|_| invalid())?;
            return get(ASSETS, asset_path(&url)?, limit);
        }
        if code != 200 {
            return Err(io::Error::other(format!("HTTP {code}")));
        }
        let mut bytes = Vec::new();
        let mut buf = [0u8; 32768];
        loop {
            if Instant::now() >= deadline {
                return Err(io::ErrorKind::TimedOut.into());
            }
            let mut n = 0;
            ok(WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n))?;
            if n == 0 {
                return Ok(bytes);
            }
            if bytes.len() + n as usize > limit {
                return Err(invalid());
            }
            bytes.extend_from_slice(&buf[..n as usize]);
        }
    }
}

#[cfg(unix)]
pub(super) fn get(host: &str, path: &str, limit: usize) -> Result<Vec<u8>> {
    use std::io::Read;
    use std::process::{Command, Stdio};

    // -q must be first. No curlrc, shell, automatic redirect, cookies or user-supplied URL.
    let mut child = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "--silent",
            "--globoff",
            "--proto",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--write-out",
            "\\n%{response_code} %{redirect_url}",
            "--url",
        ])
        .arg(format!("https://{host}{path}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let max = limit + 8192 + 5;
    let result = child.stdout.take().ok_or_else(invalid)?.take(max as u64 + 1).read_to_end(&mut bytes);
    if result.is_err() || bytes.len() > max {
        let _ = child.kill();
        let _ = child.wait();
        return Err(invalid());
    }
    if !child.wait()?.success() {
        return Err(invalid());
    }
    let cut = bytes.iter().rposition(|&b| b == b'\n').ok_or_else(invalid)?;
    let info = std::str::from_utf8(&bytes[cut + 1..]).map_err(|_| invalid())?;
    let (status, url) = info.split_once(' ').ok_or_else(invalid)?;
    if host == "github.com" && matches!(status, "301" | "302" | "303" | "307" | "308") {
        return get(ASSETS, asset_path(url)?, limit);
    }
    if status != "200" || !url.is_empty() || cut > limit {
        return Err(invalid());
    }
    bytes.truncate(cut);
    Ok(bytes)
}

#[cfg(test)]
#[test]
fn redirects_require_the_exact_https_asset_origin() {
    for left in ["http://", "https://other.", "https://user@"] {
        assert!(asset_path(&format!("{left}{ASSETS}/github-production-release-asset/1517558107/x")).is_err());
    }
    for right in [
        ".other",
        "@other",
        ":80",
        "/other",
        "/github-production-release-asset/1/a",
        "/github-production-release-asset/1517558107/\r\n",
    ] {
        assert!(asset_path(&format!("https://{ASSETS}{right}")).is_err());
    }
    assert!(asset_path(&format!("https://{ASSETS}/github-production-release-asset/1517558107/a?x=1")).is_ok());
}
