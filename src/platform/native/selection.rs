//! 모니터마다 입력을 받는 창 위에 선택 윤곽과 도구 모음을 그린다.
//! 선택 대상이 확정되고 모든 창이 사라진 다음에만 픽셀을 읽는다.
mod frame;
mod motion;
mod paint;
mod picker;
mod window;
mod video;
pub(crate) use video::video;
pub(crate) fn exclude(window:&dyn iced::window::Window,enable:bool)->bool{
    let Ok(handle)=window.window_handle() else{return false};
    let iced::window::raw_window_handle::RawWindowHandle::Win32(raw)=handle.as_raw() else{return false};
    // SAFETY: this is our current Iced control window, used only within window::run.
    unsafe{SetWindowDisplayAffinity(raw.hwnd.get() as HWND,if enable{WDA_EXCLUDEFROMCAPTURE}else{WDA_NONE})!=0}
}
pub(crate) use frame::Runtime;

use crate::{
    domain::{
        region::{Bounds, Pixels, Rect},
        Code,
    },
    platform::capture::{self, Screen},
};
use paint::{Panel, Scene, CLEAR};
use picker::{BoxPx, Button, Mode, Picker, Pt, Target};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const CLASS: *const u16 = w!("SnapperDrop.008.Select");
const CANCEL: u32 = WM_APP + 33;
const CHANGED: u32 = WM_APP + 34;
const INPUT: isize = 0;
const SHADE: isize = 1;
const TOOLBAR: isize = 2;
thread_local! { static SCENE:Cell<Scene>=Cell::new(Scene::default()); }

fn check_layout(before: &[Screen]) -> Result<(), Code> {
    capture::verify_layout(before, &capture::screens()?)
}

// SAFETY: 등록한 클래스의 창 프로시저다. 핸들과 그리기 컨텍스트를 보관하지 않는다.
unsafe extern "system" fn overlay(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_ERASEBKGND => return 1,
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut paint);
                let scene = SCENE.get();
                match GetWindowLongPtrW(hwnd, GWLP_USERDATA) {
                    INPUT => {
                        FillRect(dc, &paint.rcPaint, GetStockObject(BLACK_BRUSH));
                    }
                    SHADE => {
                        let mut r = RECT::default();
                        GetWindowRect(hwnd, &mut r);
                        paint::shade(dc, paint.rcPaint, r, scene.highlight);
                    }
                    tag => {
                        let mut client = RECT::default();
                        GetClientRect(hwnd, &mut client);
                        let hover = scene.hover_on((tag - TOOLBAR) as usize);
                        paint::toolbar(dc, client, scene.mode, hover, scene.lang);
                    }
                }
                EndPaint(hwnd, &paint);
                return 0;
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                PostMessageW(hwnd, CHANGED, 0, 0);
                return 0;
            }
            WM_CLOSE | WM_CANCELMODE | WM_CAPTURECHANGED => {
                PostMessageW(hwnd, CANCEL, 0, 0);
                return 0;
            }
            WM_ACTIVATEAPP if w == 0 => {
                PostMessageW(hwnd, CANCEL, 0, 0);
            }
            _ => {}
        }
        DefWindowProcW(hwnd, msg, w, l)
    }
}

struct Layer {
    input: HWND,
    shade: HWND,
    bar: HWND,
    panel: Panel,
    bounds: Bounds,
}
struct Overlays {
    handles: Vec<HWND>,
    layers: Vec<Layer>,
}

impl Drop for Overlays {
    fn drop(&mut self) {
        // SAFETY: 촬영 스레드의 점유와 생성한 창만 역순으로 해제한다.
        unsafe {
            ReleaseCapture();
            for hwnd in self.handles.drain(..).rev() {
                DestroyWindow(hwnd);
            }
            UnregisterClassW(CLASS, GetModuleHandleW(null()));
        }
        SCENE.set(Scene::default());
    }
}

impl Overlays {
    fn create(screens: &[Screen]) -> Result<Self, Code> {
        // SAFETY: 창 클래스와 모든 창은 이 요청 전용 스레드에서만 사용한다.
        unsafe {
            let class = WNDCLASSW {
                hInstance: GetModuleHandleW(null()),
                lpfnWndProc: Some(overlay),
                hCursor: LoadCursorW(null_mut(), IDC_CROSS),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 {
                return Err(Code::WindowFailed);
            }
            let mut this = Self { handles: Vec::new(), layers: Vec::new() };
            for (index, screen) in screens.iter().enumerate() {
                let b = screen.bounds;
                let panel = Panel::new(b, screen.scale);
                let full = BoxPx::screen(b);
                let input = this.layer(full, INPUT, 1)?;
                let shade = this.layer(full, SHADE, 137)?;
                let bar = this.layer(panel.rect, TOOLBAR + index as isize, 255)?;
                this.layers.push(Layer { input, shade, bar, panel, bounds: b });
            }
            check_layout(screens)?;
            for &h in &this.handles {
                ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            let first = this.layers.first().ok_or(Code::AreaUnavailable)?.input;
            SetForegroundWindow(first);
            SetFocus(first);
            Ok(this)
        }
    }

    fn layer(&mut self, rect: BoxPx, tag: isize, opacity: u8) -> Result<HWND, Code> {
        // 색상 키로 투명해진 곳에서도 아래 앱으로 클릭이 새지 않도록 별도 입력층을 둔다.
        let mut style = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW;
        if tag != INPUT {
            style |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
        }
        // SAFETY: 반환 핸들은 즉시 등록한다. 뒤의 설정이 실패해도 Drop이 정리한다.
        unsafe {
            let hwnd = CreateWindowExW(
                style,
                CLASS,
                w!("SnapperDrop"),
                WS_POPUP,
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            if hwnd.is_null() {
                return Err(Code::WindowFailed);
            }
            self.handles.push(hwnd);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, tag);
            let flags = if tag == INPUT { LWA_ALPHA } else { LWA_ALPHA | LWA_COLORKEY };
            if SetLayeredWindowAttributes(hwnd, CLEAR, opacity, flags) == 0 {
                return Err(Code::WindowFailed);
            }
            let mut actual = RECT::default();
            if GetWindowRect(hwnd, &mut actual) == 0
                || (actual.left, actual.top, actual.right, actual.bottom)
                    != (rect.left, rect.top, rect.right, rect.bottom)
            {
                return Err(Code::DisplayChanged);
            }
            Ok(hwnd)
        }
    }

    fn index(&self, p: Pt) -> Option<usize> {
        self.layers.iter().position(|l| BoxPx::screen(l.bounds).contains(p))
    }

    fn hover(&self, p: Pt) -> Option<(usize, Button)> {
        self.layers.iter().enumerate().find_map(|(i, l)| l.panel.hit(p).map(|button| (i, button)))
    }

    fn display(&self, picker: &Picker, p: Pt) -> Option<window::Window> {
        let drag = picker.drag().zip(picker.owner());
        let toolbar = picker.toolbar && drag.is_none();
        let hover = if toolbar { self.hover(p) } else { None };
        let window = if picker.mode == Mode::Window && hover.is_none() { window::at(p) } else { None };
        let highlight = match picker.mode {
            Mode::Area => drag.map(|(start, index)| {
                let area = BoxPx::screen(self.layers[index].bounds);
                BoxPx::between(
                    start,
                    Pt { x: p.x.clamp(area.left, area.right), y: p.y.clamp(area.top, area.bottom) },
                )
            }),
            Mode::Window => window.map(|w| w.rect),
            Mode::Monitor => self.index(p).map(|i| BoxPx::screen(self.layers[i].bounds)),
        };
        let next = Scene { lang: SCENE.get().lang, mode: picker.mode, toolbar, hover, highlight };
        let prev = SCENE.replace(next);
        if next != prev {
            // SAFETY: 모든 층은 선택 루프가 끝날 때까지 존재한다.
            unsafe {
                for (index, l) in self.layers.iter().enumerate() {
                    if prev.highlight != highlight && drag.is_none_or(|(_, owner)| owner == index) {
                        paint::shade_changes(l.bounds, prev.highlight, highlight, |rect| {
                            InvalidateRect(l.shade, &rect, 0);
                        });
                        // 연속 입력 때문에 WM_PAINT가 밀리지 않도록 두 변을 함께 갱신한다.
                        if drag.is_some() {
                            UpdateWindow(l.shade);
                        }
                    }
                    if prev.toolbar != toolbar {
                        ShowWindow(l.bar, if toolbar { SW_SHOWNOACTIVATE } else { SW_HIDE });
                    }
                    if toolbar
                        && (prev.mode != next.mode
                            || prev.hover_on(index) != next.hover_on(index)
                            || !prev.toolbar)
                    {
                        InvalidateRect(l.bar, null(), 0);
                    }
                }
            }
        }
        window
    }
}

fn choose(screens: &[Screen], area_only: bool, initial: Mode) -> Result<Target, Code> {
    let layers = Overlays::create(screens)?;
    let mut picker = Picker::default();
    picker.set_mode(initial);
    if area_only {
        picker.toolbar = false;
        // The bars were created visible. Hide them on the first display pass.
        SCENE.set(Scene { toolbar: true, ..SCENE.get() });
    }
    // SAFETY: 이 스레드가 소유한 모니터별 입력 창의 메시지만 촬영에 사용한다.
    unsafe {
        let mut pos = POINT::default();
        GetCursorPos(&mut pos);
        let mut shown = layers.display(&picker, pos.into());
        let mut drag = None;
        while let Some(ev) = motion::next_message(drag.as_mut()) {
            let p = Pt::from(ev.pt);
            match ev.message {
                CHANGED => return Err(Code::DisplayChanged),
                CANCEL | WM_RBUTTONDOWN => return Err(Code::Cancelled),
                WM_KEYDOWN => {
                    let key = ev.wParam as u16;
                    if key == VK_ESCAPE {
                        return Err(Code::Cancelled);
                    }
                    if area_only || picker.owner().is_some() || ev.lParam & (1 << 30) != 0 {
                        continue;
                    }
                    match key {
                        VK_1 | VK_NUMPAD1 => picker.set_mode(Mode::Area),
                        VK_2 | VK_NUMPAD2 => picker.set_mode(Mode::Window),
                        VK_3 | VK_NUMPAD3 => picker.set_mode(Mode::Monitor),
                        VK_TAB => picker.toggle(),
                        _ => continue,
                    }
                    shown = layers.display(&picker, p);
                }
                WM_MOUSEMOVE => shown = layers.display(&picker, p),
                WM_LBUTTONDOWN if picker.owner().is_none() => {
                    let Some(index) = layers.layers.iter().position(|l| l.input == ev.hwnd) else {
                        continue;
                    };
                    if layers.index(p) != Some(index) {
                        return Err(Code::DisplayChanged);
                    }
                    if picker.toolbar {
                        if let Some((_, button)) = layers.hover(p) {
                            match button {
                                Button::Close => return Err(Code::Cancelled),
                                Button::Select(mode) => picker.set_mode(mode),
                                Button::Padding => {}
                            }
                            shown = layers.display(&picker, p);
                            continue;
                        }
                    }
                    if picker.mode == Mode::Window && window::at(p) != shown {
                        return Err(Code::WindowFailed);
                    }
                    picker.down(index, p, shown)?;
                    SetCapture(ev.hwnd);
                    if GetCapture() != ev.hwnd {
                        return Err(Code::Cancelled);
                    }
                    shown = layers.display(&picker, p);
                    if picker.drag().is_some() {
                        drag = motion::DragFrames::start(ev.hwnd);
                    }
                }
                WM_LBUTTONUP => {
                    let Some(index) = picker.owner() else {
                        continue;
                    };
                    let layer = &layers.layers[index];
                    if ev.hwnd != layer.input || GetCapture() != layer.input {
                        return Err(Code::Cancelled);
                    }
                    if picker.mode != Mode::Area && picker.toolbar && layers.hover(p).is_some() {
                        return Err(Code::Cancelled);
                    }
                    let current = if picker.mode == Mode::Window { window::at(p) } else { None };
                    return picker.finish(layer.bounds, p, current);
                }
                _ => {
                    TranslateMessage(&ev);
                    DispatchMessageW(&ev);
                }
            }
        }
    }
    Err(Code::Cancelled)
}

pub(crate) fn select(
    lang: crate::i18n::Language,
    target: super::CaptureTarget,
) -> Result<image::RgbaImage, Code> {
    // SAFETY: 선택 스레드는 촬영 한 번 뒤 종료된다. 다른 창의 배율 설정을 바꾸지 않는다.
    if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null() {
        return Err(Code::DisplayChanged);
    }
    capture::wait_for_hide()?;
    let screens = capture::screens()?;
    SCENE.set(Scene { lang, ..Scene::default() });
    let initial = match target {
        super::CaptureTarget::Window => Mode::Window,
        super::CaptureTarget::Screen => Mode::Monitor,
        super::CaptureTarget::Area => Mode::Area,
    };
    let target = choose(&screens, false, initial)?;
    // choose가 모든 선택 창을 파괴한 뒤 합성 완료와 대상을 재확인한다.
    capture::wait_for_hide()?;
    check_layout(&screens)?;
    let image = match target {
        Target::Screen(index, pixels) => screens.get(index).ok_or(Code::DisplayChanged)?.read(pixels)?,
        Target::Window(window) => frame::read(window)?,
    };
    check_layout(&screens)?;
    Ok(image)
}

pub(crate) fn record(output: crate::storage::series::Output) -> Result<Option<image::RgbaImage>, Code> {
    // SAFETY: this dedicated selection worker terminates after this recording.
    if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null() {
        return Err(Code::DisplayChanged);
    }
    capture::wait_for_hide()?;
    let screens = capture::screens()?;
    let Target::Screen(index, pixels) = choose(&screens, true, Mode::Area)? else { return Err(Code::InvalidSelection) };
    if u64::from(pixels.width) * u64::from(pixels.height) > 9_000_000 {
        return Err(Code::InvalidSelection);
    }
    capture::wait_for_hide()?;
    let screen = screens.get(index).ok_or(Code::DisplayChanged)?;
    crate::storage::series::capture(output, || {
        // SAFETY: only sample Escape while this explicitly requested clip is in progress.
        if unsafe { GetAsyncKeyState(VK_ESCAPE.into()) } < 0 { return Err(Code::Cancelled); }
        check_layout(&screens)
    }, || {
        check_layout(&screens)?;
        let frame = screen.read(pixels)?;
        check_layout(&screens)?;
        Ok(frame)
    })
}
