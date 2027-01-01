//! 카드와 트레이 메뉴를 해당 모니터의 작업 영역 안에 물리 좌표로 배치한다.
use iced::{window, Size};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    },
    UI::{
        HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER},
    },
};

fn card_bounds(work: RECT, size: Size, dpi: u32) -> RECT {
    let px = |value: f32| (value * dpi as f32 / 96.).round() as i32;
    let (w, h) = (px(size.width).min(work.right - work.left), px(size.height).min(work.bottom - work.top));
    let left = (work.right - w - px(12.)).max(work.left);
    let top = (work.bottom - h - px(12.)).max(work.top);
    RECT { left, top, right: left + w, bottom: top + h }
}

pub(crate) fn position_card(window: &dyn window::Window, size: Size) -> bool {
    let Ok(handle) = window.window_handle() else { return false };
    let window::raw_window_handle::RawWindowHandle::Win32(raw) = handle.as_raw() else { return false };
    let hwnd = raw.hwnd.get() as HWND;
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: 펼치기 전의 모니터를 기준으로 테두리 없는 카드의 위치와 크기를 한 번에 바꾼다.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        // During a move the HWND can still report the previous display's scale.
        let (mut dpi, mut dy) = (0, 0);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy) < 0 || dpi == 0 {
            dpi = GetDpiForWindow(hwnd);
            if dpi == 0 { return false; }
        }
        let r = card_bounds(info.rcWork, size, dpi);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOACTIVATE | SWP_NOZORDER,
        ) != 0
    }
}

fn bounds(point: POINT, work: RECT, size: Size, dpi: u32) -> RECT {
    let px = |value: f32| (value * dpi as f32 / 96.).round() as i32;
    let fit = |at: i32, min: i32, max: i32, len: i32| {
        let pad = px(6.).min(((max - min - len) / 2).max(0));
        at.clamp(min + pad, (max - pad - len).max(min + pad))
    };
    let width = px(size.width).min(work.right - work.left);
    let height = px(size.height).min(work.bottom - work.top);
    let above = point.y - px(8.) - height;
    let y = if above >= work.top { above } else { point.y + px(8.) };
    let left = fit(point.x - width / 2, work.left, work.right, width);
    let top = fit(y, work.top, work.bottom, height);
    RECT { left, top, right: left + width, bottom: top + height }
}

// window::run 콜백의 수명 안에서만 핸들을 사용한다.
pub(crate) fn position_tray_menu(window: &dyn window::Window, x: i32, y: i32, size: Size) {
    let Ok(raw) = window.window_handle() else { return };
    let window::raw_window_handle::RawWindowHandle::Win32(raw) = raw.as_raw() else { return };
    let hwnd = raw.hwnd.get() as HWND;
    let point = POINT { x, y };
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: 모니터와 현재 메뉴 창만 조회한다. 출력 버퍼는 호출 동안 유효하다.
    unsafe {
        let monitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let (mut dx, mut dy) = (96, 96);
        if GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) < 0 || dx == 0 {
            dx = 96;
        }
        let r = bounds(point, info.rcWork, size, dx);
        // 표시는 Iced가 맡는다. 위치 지정이 실패해도 기본 위치에서 열 수 있다.
        SetWindowPos(hwnd, HWND_TOPMOST, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOACTIVATE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folded_expanded_and_settings_stay_on_the_same_scaled_secondary_monitor() {
        let work = RECT { left: -3840, top: -200, right: 0, bottom: 1900 };
        for size in [Size::new(262., 56.), Size::new(360., 374.), Size::new(360., 384.)] {
            let r = card_bounds(work, size, 144);
            assert_eq!((r.right, r.bottom), (-18, 1882));
            assert_eq!(r.right - r.left, (size.width * 1.5) as i32);
            assert_eq!(r.bottom - r.top, (size.height * 1.5) as i32);
        }
    }

    #[test]
    fn menu_never_extends_past_a_small_high_dpi_work_area() {
        let work = RECT { left: -750, right: -150, top: -240, bottom: 190 };
        let menu = bounds(POINT { x: -755, y: 205 }, work, Size::new(276., 224.), 288);
        assert_eq!((menu.left, menu.top, menu.right, menu.bottom), (-750, -240, -150, 190));
    }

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
