//! 트레이가 있는 모니터의 물리 좌표에 숨겨진 Iced 메뉴 창을 배치한다.
use iced::{window, Size};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{SetForegroundWindow, SetWindowPos, HWND_TOPMOST, SWP_SHOWWINDOW},
    },
};

fn bounds(point: POINT, work: RECT, size: Size, dpi: u32) -> RECT {
    let px = |value: f32| (value * dpi as f32 / 96.).round() as i32;
    let fit = |at: i32, min: i32, max: i32, len: i32| {
        let pad = px(6.).min(((max - min - len) / 2).max(0));
        at.clamp(min + pad, (max - pad - len).max(min + pad))
    };
    let width = px(size.width);
    let height = px(size.height);
    let above = point.y - px(8.) - height;
    let y = if above >= work.top { above } else { point.y + px(8.) };
    let left = fit(point.x - width / 2, work.left, work.right, width);
    let top = fit(y, work.top, work.bottom, height);
    RECT { left, top, right: left + width, bottom: top + height }
}

// window::run 콜백의 수명 안에서만 핸들을 사용한다.
pub(crate) fn show_tray_menu(window: &dyn window::Window, x: i32, y: i32, size: Size) -> bool {
    let Ok(raw) = window.window_handle() else { return false };
    let window::raw_window_handle::RawWindowHandle::Win32(raw) = raw.as_raw() else { return false };
    let hwnd = raw.hwnd.get() as HWND;
    let point = POINT { x, y };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: 모니터와 현재 메뉴 창만 조회한다. 출력 버퍼는 호출 동안 유효하다.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let (mut dx, mut dy) = (96, 96);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 || dx == 0 {
            dx = 96;
        }
        let r = bounds(point, info.rcWork, size, dx);
        if SetWindowPos(hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_SHOWWINDOW)
            == 0
        {
            return false;
        }
        // 메뉴가 포커스를 받아야 바깥 클릭을 Unfocused로 처리할 수 있다.
        SetForegroundWindow(hwnd);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_fits_edges_negative_origins_and_scaled_displays() {
        let size = Size::new(276., 224.);
        let work = RECT { left: -1920, top: -180, right: 0, bottom: 850 };
        for dpi in [96, 120, 144, 192] {
            for x in [-1920, -960, -1] {
                for y in [-200, 100, 875] {
                    let r = bounds(POINT { x, y }, work, size, dpi);
                    assert!(r.left >= work.left && r.right <= work.right);
                    assert!(r.top >= work.top && r.bottom <= work.bottom);
                    assert_eq!(r.right - r.left, 276 * dpi as i32 / 96);
                    assert_eq!(r.bottom - r.top, 224 * dpi as i32 / 96);
                    assert!(r.bottom < y || r.top > y);
                }
            }
        }
    }
}
