//! Wayland에서 명시적 영역 캡처가 지원될 때만 시스템 선택 화면을 연다.
use crate::domain::Code;
use ashpd::{
    desktop::{screenshot::{AvailableTargets, ScreenshotOptions, ScreenshotProxy}, ResponseError},
    Error as PortalFailure, PortalError,
};
use image::{ImageFormat, ImageReader, RgbaImage};
use std::{fs, io::BufReader, path::PathBuf};
use url::Url;

fn failure(e: PortalFailure) -> Code {
    match e {
        PortalFailure::Response(ResponseError::Cancelled)
        | PortalFailure::Portal(PortalError::Cancelled(_)) => Code::Cancelled,
        PortalFailure::Portal(PortalError::NotAllowed(_)) => Code::PermissionDenied,
        PortalFailure::PortalNotFound(_) | PortalFailure::RequiresVersion(..) => Code::AreaUnavailable,
        _ => Code::CaptureFailed,
    }
}

fn local_path(uri: &str) -> Result<PathBuf, Code> {
    let url = Url::parse(uri).map_err(|_| Code::CaptureFailed)?;
    if url.scheme() != "file" || url.host_str().is_some()
        || url.query().is_some() || url.fragment().is_some() {
        return Err(Code::CaptureFailed);
    }
    let path = url.to_file_path().map_err(|_| Code::CaptureFailed)?;
    if !path.is_absolute() { return Err(Code::CaptureFailed); }
    Ok(path)
}

async fn request() -> Result<PathBuf, Code> {
    let proxy = ScreenshotProxy::new().await.map_err(failure)?;
    if proxy.version() < 3 ||
        !proxy.available_targets().await.map_err(failure)?.contains(AvailableTargets::AREA) {
        return Err(Code::AreaUnavailable);
    }
    let options = ScreenshotOptions::default().set_target(AvailableTargets::AREA);
    let answer = proxy.screenshot(None, options).await.map_err(failure)?
        .response().map_err(failure)?;
    local_path(answer.uri().as_str())
}

pub fn area() -> Result<RgbaImage, Code> {
    let path = tauri::async_runtime::block_on(request())?;
    let meta = fs::symlink_metadata(&path).map_err(|_| Code::CaptureFailed)?;
    if !meta.is_file() || meta.len() > 256 * 1024 * 1024 {
        return Err(Code::CaptureFailed);
    }
    let file = fs::File::open(path).map_err(|_| Code::CaptureFailed)?;
    let mut reader = ImageReader::with_format(BufReader::new(file), ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    Ok(reader.decode().map_err(|_| Code::CaptureFailed)?.into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portal_does_not_follow_external_resources() {
        for uri in ["https://example.invalid/a.png", "file://remote/test.png", "file:///tmp/a#b"] {
            assert!(local_path(uri).is_err());
        }
        assert_eq!(local_path("file:///tmp/a%20b.png").unwrap(), PathBuf::from("/tmp/a b.png"));
    }
}
