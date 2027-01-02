//! 입력과 촬영 사이에 핸들이 재사용되거나 창이 이동하면 해당 선택을 버린다.
use super::picker::{BoxPx, Pt};
use crate::domain::Code;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS},
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub handle: isize,
    pub process: u32,
    pub thread: u32,
    pub rect: BoxPx,
}

enum Hit {
    Skip,
    Blocked,
    App(Window),
}

fn shell(class: &[u16]) -> bool {
    [
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
        "Progman",
        "WorkerW",
        "#32768",
        "tooltips_class32",
    ]
    .iter()
    .any(|name| class.iter().copied().eq(name.encode_utf16()))
}

fn inspect(hwnd: HWND, point: Option<Pt>) -> Hit {
    let mut pid = 0;
    // SAFETY: 공개된 창 속성만 조회한다. 모든 출력은 이 호출의 지역 변수에 기록한다.
    unsafe {
        let thread = GetWindowThreadProcessId(hwnd, &mut pid);
        if thread == 0
            || (point.is_some() && pid == std::process::id())
            || IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
        {
            return Hit::Skip;
        }
        let mut r = RECT::default();
        if GetWindowRect(hwnd, &mut r) == 0 {
            return Hit::Skip;
        }
        let rect = |r: RECT| BoxPx {
            left: r.left,
            top: r.top,
            right: r.right,
            bottom: r.bottom,
        };
        if point.is_some_and(|p| !rect(r).contains(p)) {
            return Hit::Skip;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        ) >= 0
            && cloaked != 0
        {
            return Hit::Skip;
        }
        let mut visible = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut visible).cast(),
            size_of::<RECT>() as u32,
        ) >= 0
        {
            r = visible;
        }
        let rect = rect(r);
        if r.left >= r.right || r.top >= r.bottom || point.is_some_and(|p| !rect.contains(p)) {
            return Hit::Skip;
        }
        let mut class = [0u16; 256];
        let len = GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32);
        let mut affinity = 0;
        if len <= 0
            || shell(&class[..len as usize])
            || hwnd == GetShellWindow()
            || hwnd == GetDesktopWindow()
            || GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CHILD != 0
            || (GetWindowDisplayAffinity(hwnd, &mut affinity) != 0 && affinity != 0)
        {
            return Hit::Blocked;
        }
        Hit::App(Window {
            handle: hwnd as isize,
            process: pid,
            thread,
            rect,
        })
    }
}

struct Search {
    point: Pt,
    hit: Option<Window>,
}

unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
    // SAFETY: EnumWindows는 호출한 스레드에서 동기식으로 Search를 빌린다.
    let search = unsafe { &mut *(data as *mut Search) };
    match inspect(hwnd, Some(search.point)) {
        Hit::Skip => return 1,
        Hit::Blocked => (),
        Hit::App(window) => search.hit = Some(window),
    }
    0
}

pub(super) fn at(point: Pt) -> Option<Window> {
    let mut search = Search { point, hit: None };
    // SAFETY: 순회가 끝날 때까지 Search와 콜백이 유효하다.
    unsafe {
        EnumWindows(Some(visit), (&raw mut search) as LPARAM);
    }
    search.hit
}

impl Window {
    pub fn follow(self) -> Result<Self, Code> {
        if let Hit::App(next) = inspect(self.handle as HWND, None) {
            let size = |r: BoxPx| (r.right - r.left, r.bottom - r.top);
            if next.process == self.process
                && next.thread == self.thread
                && size(next.rect) == size(self.rect)
            {
                return Ok(next);
            }
        }
        Err(Code::WindowFailed)
    }

    pub fn verify(self) -> Result<(), Code> {
        match inspect(self.handle as HWND, None) {
            Hit::App(w) if w == self => Ok(()),
            _ => Err(Code::WindowFailed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Exercise the post-picker recording path on this test's white window
    // only. No desktop, pointer effects, keyboard or audio inputs are opened.
    fn verify_occluded_movie(target: Window) {
        use crate::storage::video::{preview, Options, Session, Stage};
        use std::time::{Duration, Instant};
        let screens = crate::platform::capture::screens().unwrap();
        let root = tempfile::tempdir().unwrap();
        let session = Session::new(19, Options::default());
        let clock = session.clone();
        let timer = std::thread::spawn(move || {
            let start = Instant::now();
            while clock.stage() == Stage::Selecting {
                assert!(start.elapsed() < Duration::from_secs(5));
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(clock.change(Stage::Live));
            std::thread::sleep(Duration::from_secs(5));
            assert!(clock.change(Stage::Paused));
            std::thread::sleep(Duration::from_secs(1));
            assert!(clock.change(Stage::Live));
            std::thread::sleep(Duration::from_secs(5));
            clock.stop();
        });
        let movie = super::super::video::record_selection(
            super::super::Target::Window(target),
            screens,
            &session,
            root.path(),
        )
        .unwrap();
        timer.join().unwrap();
        assert!(!movie.sound && !movie.interrupted);
        assert!((movie.duration.as_secs_f64() - 10.).abs() < 0.25);
        for ms in [500, 4800, 5200, 9500] {
            let png = preview(&movie, Duration::from_millis(ms)).unwrap();
            let img = image::load_from_memory(&png).unwrap().into_rgb8();
            // The right half of the selected window is behind a black window.
            for x in [img.width() / 4, 3 * img.width() / 4] {
                assert!(img.get_pixel(x, img.height() / 2).0.iter().all(|v| *v > 240));
            }
        }
        eprintln!("WGC occluded MP4 {:?}, passed both sides of pause", movie.duration);
    }

    #[test]
    #[ignore = "Windows 11 대화형 세션에서 합성 창 두 개로 실제 WGC를 확인한다"]
    fn occluded_synthetic_window_uses_its_own_pixels() {
        use std::ptr::{null, null_mut};
        use windows_sys::{
            core::w,
            Win32::{Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW, UI::HiDpi::*},
        };
        // SAFETY: 이 시험 스레드가 만든 HWND 두 개만 사용한다. 사용자 화면 또는 다른 앱을 읽지 않는다.
        unsafe {
            let _runtime = super::super::Runtime::start().unwrap();
            let previous = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            assert!(!previous.is_null());
            // Restrict the fixture to a known physical display. Only the two
            // HWNDs owned by this test are passed to the capture backend.
            let screens = crate::platform::capture::screens().unwrap();
            let index = std::env::var("SNAPPERDROP_TEST_DISPLAY")
                .map(|s| s.parse::<usize>().expect("expected a display index"))
                .unwrap_or(0);
            let screen = &screens[index];
            let bounds = screen.bounds;
            assert!(bounds.width >= 344 && bounds.height >= 184);
            let (x, y) = (bounds.x + 24, bounds.y + 24);
            eprintln!("fixture display {index}, scale {:.2}", screen.scale);
            let module = GetModuleHandleW(null());
            let create = |offset, class, color| {
                let spec = WNDCLASSW {
                    hInstance: module,
                    lpszClassName: class,
                    lpfnWndProc: Some(DefWindowProcW),
                    hbrBackground: GetStockObject(color),
                    ..Default::default()
                };
                assert_ne!(RegisterClassW(&spec), 0);
                let h = CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    class,
                    w!("SnapperDrop 008"),
                    WS_POPUP,
                    x + offset,
                    y,
                    240,
                    160,
                    null_mut(),
                    null_mut(),
                    module,
                    null(),
                );
                assert!(!h.is_null());
                ShowWindow(h, SW_SHOWNOACTIVATE);
                UpdateWindow(h);
                h
            };
            let white = create(0, w!("SnapperDrop.008.White"), WHITE_BRUSH);
            let black = create(80, w!("SnapperDrop.008.Black"), BLACK_BRUSH);
            crate::platform::capture::wait_for_hide().unwrap();
            let mut captured = Vec::new();
            for hwnd in [white, black, white, black] {
                let Hit::App(target) = inspect(hwnd, None) else {
                    panic!("합성 창을 만들 수 없습니다.")
                };
                assert_eq!(target.process, std::process::id());
                assert_eq!(target.rect.left, if hwnd == white { x } else { x + 80 });
                assert_eq!(target.rect.top, y);
                assert_eq!(target.rect.right - target.rect.left, 240);
                assert_eq!(target.rect.bottom - target.rect.top, 160);
                let record = captured.is_empty()
                    && std::env::var("SNAPPERDROP_WGC_MOVIE").as_deref() == Ok("run");
                let worker = std::thread::spawn(move || {
                    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                    if record {
                        verify_occluded_movie(target);
                    }
                    if crate::storage::video::available() {
                        let stream = super::super::frame::Stream::start(target,true)?;
                        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
                        let mut frame = None;
                        for _ in 0..120 {
                            if let Some(pixels) = stream.next()? {
                                frame = Some(pixels);
                            }
                            if std::time::Instant::now() > deadline {
                                break;
                            }
                            std::thread::sleep(std::time::Duration::from_millis(4));
                        }
                        let frame = frame.ok_or(Code::CaptureFailed)?;
                        assert_eq!(frame.dimensions(), (240, 160));
                        assert_eq!(
                            frame.get_pixel(140, 80).0,
                            super::super::frame::read(target)?.get_pixel(140, 80).0
                        );
                    }
                    super::super::frame::read(target)
                });
                while !worker.is_finished() {
                    let mut ev = MSG::default();
                    while PeekMessageW(&mut ev, null_mut(), 0, 0, PM_REMOVE) != 0 {
                        TranslateMessage(&ev);
                        DispatchMessageW(&ev);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(8));
                }
                let frame = worker.join().unwrap();
                captured.push(frame);
            }
            DestroyWindow(black);
            DestroyWindow(white);
            UnregisterClassW(w!("SnapperDrop.008.White"), module);
            UnregisterClassW(w!("SnapperDrop.008.Black"), module);
            SetThreadDpiAwarenessContext(previous);
            for (frame, expected) in captured.into_iter().zip([255u8, 0, 255, 0]) {
                let frame = frame.unwrap();
                assert_eq!(frame.dimensions(), (240, 160));
                for x in [20, 140, 210] {
                    assert_eq!(frame.get_pixel(x, 80).0, [expected, expected, expected, 255]);
                }
            }
        }
    }
    #[test]
    fn desktop_and_taskbars_are_not_window_targets() {
        for class in [
            "Progman",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
            "WorkerW",
            "#32768",
        ] {
            assert!(shell(&class.encode_utf16().collect::<Vec<_>>()));
        }
        assert!(!shell(&"Notepad".encode_utf16().collect::<Vec<_>>()));
    }
}
