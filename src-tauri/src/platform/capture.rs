use crate::domain::{region::{Bounds, Pixels}, Code};
#[cfg(feature = "shell-tauri")]
use crate::domain::region::Rect;
use image::RgbaImage;
#[cfg(feature = "shell-tauri")]
use tauri::WebviewWindow;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: u32,
    pub bounds: Bounds,
    pub scale: f64,
    native: Bounds,
}

pub fn wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        // GTK 등에서 상속된 Wayland 소켓을 소비하기 전에 최초 판정을 보존한다.
        static SESSION: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *SESSION.get_or_init(|| use_portal(
            &std::env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            std::env::var_os("WAYLAND_DISPLAY").is_some_and(|s| !s.is_empty()),
            std::env::var_os("WAYLAND_SOCKET").is_some(),
        ))
    }
    #[cfg(not(target_os = "linux"))]
    { false }
}

#[cfg(any(target_os = "linux", test))]
fn use_portal(session: &str, display: bool, inherited_socket: bool) -> bool {
    if session.eq_ignore_ascii_case("x11") { return false; }
    session.eq_ignore_ascii_case("wayland") || display || inherited_socket
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(all(windows, feature = "shell-iced"))]
    fn selection_rejects_disconnected_moved_rescaled_or_replaced_monitors() {
        let bounds = Bounds { x: -1280, y: 0, width: 1280, height: 720 };
        let screen = Screen { id: 1, bounds, native: bounds, scale: 1.25 };
        assert_eq!(verify_layout(&[screen], &[screen]), Ok(()));
        assert_eq!(verify_layout(&[screen], &[]), Err(Code::DisplayChanged));
        for changed in [
            Screen { id: 2, ..screen },
            Screen { scale: 1.5, ..screen },
            Screen { bounds: Bounds { x: 0, ..bounds }, ..screen },
            Screen { native: Bounds { width: 1440, ..bounds }, ..screen },
        ] {
            assert_eq!(verify_layout(&[screen], &[changed]), Err(Code::DisplayChanged));
        }
    }

    #[test]
    fn session_type_takes_precedence_and_inherited_sockets_require_the_portal() {
        assert!(use_portal("Wayland", false, false));
        assert!(!use_portal("x11", true, true));
        assert!(use_portal("", false, true));
        assert!(use_portal("", true, false));
        assert!(!use_portal("", false, false));
    }
}

pub fn permission() -> Result<(), Code> {
    #[cfg(target_os = "macos")]
    {
        let access = core_graphics::access::ScreenCaptureAccess;
        if !access.preflight() && !access.request() { return Err(Code::PermissionDenied); }
    }
    Ok(())
}

fn metadata(m: &xcap::Monitor) -> Result<(u32, Bounds, f64), Code> {
    let failed = |_| Code::DisplayChanged;
    let id = m.id().map_err(failed)?;
    let bounds = Bounds {
        x: m.x().map_err(failed)?, y: m.y().map_err(failed)?,
        width: m.width().map_err(failed)?, height: m.height().map_err(failed)?,
    };
    #[cfg(windows)]
    let scale = 1.0_f64;
    #[cfg(not(windows))]
    let scale = f64::from(m.scale_factor().map_err(failed)?);
    if !scale.is_finite() || scale <= 0.0 || bounds.width == 0 || bounds.height == 0 {
        return Err(Code::AreaUnavailable);
    }
    Ok((id, bounds, scale))
}

// Windows의 xcap 좌표는 물리 픽셀이고 macOS와 X11은 xcap이 자체 배율을 적용한다.
fn corresponds(a: Bounds, b: Bounds, scale: f64) -> bool {
    let tolerance = if cfg!(windows) { 0.0 } else { 1.0 };
    let eq = |p: f64, q: f64| (p - (q * scale).round()).abs() <= tolerance;
    eq(a.x.into(), b.x.into()) && eq(a.y.into(), b.y.into())
        && eq(a.width.into(), b.width.into()) && eq(a.height.into(), b.height.into())
}

#[cfg(all(feature = "shell-iced", windows))]
pub fn verify_layout(before: &[Screen], after: &[Screen]) -> Result<(), Code> {
    if !before.is_empty() && before == after { Ok(()) } else { Err(Code::DisplayChanged) }
}

#[cfg(all(feature = "shell-iced", windows))]
pub fn screens() -> Result<Vec<Screen>, Code> {
    let mut screens = Vec::new();
    for monitor in xcap::Monitor::all().map_err(|_| Code::AreaUnavailable)? {
        let (id, bounds, _) = metadata(&monitor)?;
        // 네이티브 선택 창과 xcap이 모두 물리 좌표를 쓴다. 배율은 변경 감지에만 쓴다.
        let scale = f64::from(monitor.scale_factor().map_err(|_| Code::DisplayChanged)?);
        if !scale.is_finite() || scale <= 0.0 { return Err(Code::DisplayChanged); }
        screens.push(Screen { id, bounds, native: bounds, scale });
    }
    screens.sort_by_key(|s| s.id);
    if screens.is_empty() || screens.windows(2).any(|w| w[0].id == w[1].id) {
        return Err(Code::DisplayChanged);
    }
    Ok(screens)
}

#[cfg(feature = "shell-tauri")]
pub fn screens(card: &WebviewWindow) -> Result<Vec<Screen>, Code> {
    if wayland() { return Err(Code::AreaUnavailable); }
    let devices = xcap::Monitor::all().map_err(|_| Code::AreaUnavailable)?;
    let hardware = devices.iter().map(metadata).collect::<Result<Vec<_>, _>>()?;
    let monitors = card.available_monitors().map_err(|_| Code::DisplayChanged)?;
    if monitors.is_empty() || monitors.len() != hardware.len() { return Err(Code::AreaUnavailable); }
    let mut result = Vec::new();
    for m in monitors {
        let bounds = Bounds {
            x: m.position().x, y: m.position().y,
            width: m.size().width, height: m.size().height,
        };
        let mut matches = hardware.iter().filter(|(_, native, factor)| corresponds(bounds, *native, *factor));
        let &(id, native, _) = matches.next().ok_or(Code::DisplayChanged)?;
        if matches.next().is_some() { return Err(Code::DisplayChanged); }
        let scale = m.scale_factor();
        if !scale.is_finite() || scale <= 0.0 { return Err(Code::DisplayChanged); }
        result.push(Screen { id, bounds, native, scale });
    }
    result.sort_by_key(|s| s.id);
    if result.windows(2).any(|w| w[0].id == w[1].id) { return Err(Code::DisplayChanged); }
    Ok(result)
}

pub fn wait_for_hide() -> Result<(), Code> {
    #[cfg(windows)]
    // SAFETY: DwmFlush는 매개변수나 수명 제약이 없는 합성 대기 함수다.
    unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.map_err(|_| Code::CaptureFailed)?;
    #[cfg(not(windows))]
    std::thread::sleep(std::time::Duration::from_millis(60));
    Ok(())
}

impl Screen {
    #[cfg(feature = "shell-tauri")]
    pub fn grid(&self) -> [u32; 4] {
        let b = self.bounds;
        let n = self.native;
        [b.width, b.height, n.width, n.height]
    }

    #[cfg(feature = "shell-tauri")]
    pub fn check_window(&self, window: &WebviewWindow) -> Result<(), Code> {
        let pos = window.inner_position().map_err(|_| Code::DisplayChanged)?;
        let size = window.inner_size().map_err(|_| Code::DisplayChanged)?;
        let scale = window.scale_factor().map_err(|_| Code::DisplayChanged)?;
        if pos.x != self.bounds.x || pos.y != self.bounds.y || size.width != self.bounds.width ||
            size.height != self.bounds.height || (scale - self.scale).abs() > 0.001 {
            return Err(Code::DisplayChanged);
        }
        Ok(())
    }

    #[cfg(feature = "shell-tauri")]
    pub fn pixels(&self, rect: Rect) -> Result<Pixels, Code> {
        self.bounds.region(rect, self.scale)
    }

    pub fn read(&self, selected: Pixels) -> Result<RgbaImage, Code> {
        if wayland() { return Err(Code::AreaUnavailable); }
        for monitor in xcap::Monitor::all().map_err(|_| Code::DisplayChanged)? {
            let (id, native, factor) = metadata(&monitor)?;
            if id != self.id { continue; }
            if native != self.native || !corresponds(self.bounds, native, factor) {
                return Err(Code::DisplayChanged);
            }
            let region = selected.native_region(self.bounds, native)?;
            let image = monitor.capture_region(region.x, region.y, region.width, region.height)
                .map_err(|_| Code::CaptureFailed)?;
            if image.dimensions() != (selected.width, selected.height) {
                return Err(Code::DisplayChanged);
            }
            return Ok(image);
        }
        Err(Code::DisplayChanged)
    }
}
