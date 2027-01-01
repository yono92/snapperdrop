//! 모드와 한 번의 누름은 한 촬영 요청에만 속한다. 모든 좌표는 물리 픽셀이다.
use super::{window::Window, Bounds, Code, Pixels, Rect};
use windows_sys::Win32::Foundation::POINT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Area,
    Window,
    Monitor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Target {
    Screen(usize, Pixels),
    Window(Window),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Button {
    Select(Mode),
    Close,
    Padding,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Pt {
    pub x: i32,
    pub y: i32,
}
impl From<POINT> for Pt {
    fn from(p: POINT) -> Self {
        Self { x: p.x, y: p.y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BoxPx {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl BoxPx {
    pub fn between(a: Pt, b: Pt) -> Self {
        Self { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) }
    }
    pub fn contains(self, p: Pt) -> bool {
        (self.left..self.right).contains(&p.x) && (self.top..self.bottom).contains(&p.y)
    }
    pub fn intersection(self, other: Self) -> Option<Self> {
        let part = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (part.left < part.right && part.top < part.bottom).then_some(part)
    }
    pub fn screen(b: Bounds) -> Self {
        Self {
            left: b.x,
            top: b.y,
            right: b.x.saturating_add_unsigned(b.width),
            bottom: b.y.saturating_add_unsigned(b.height),
        }
    }
}

#[derive(Clone, Copy)]
struct Press {
    index: usize,
    start: Pt,
    window: Option<Window>,
}

pub(super) struct Picker {
    pub mode: Mode,
    pub toolbar: bool,
    press: Option<Press>,
}

impl Default for Picker {
    fn default() -> Self {
        Self { mode: Mode::Area, toolbar: true, press: None }
    }
}

impl Picker {
    pub fn set_mode(&mut self, mode: Mode) {
        if self.press.is_none() {
            self.mode = mode;
        }
    }
    pub fn toggle(&mut self) {
        if self.press.is_none() {
            self.toolbar = !self.toolbar;
        }
    }
    pub fn down(&mut self, index: usize, p: Pt, window: Option<Window>) -> Result<(), Code> {
        if self.press.is_some() {
            return Err(Code::Busy);
        }
        if self.mode == Mode::Window && window.is_none() {
            return Err(Code::WindowFailed);
        }
        self.press = Some(Press { index, start: p, window });
        Ok(())
    }
    pub fn owner(&self) -> Option<usize> {
        self.press.map(|a| a.index)
    }
    pub fn drag(&self) -> Option<Pt> {
        self.press.filter(|_| self.mode == Mode::Area).map(|a| a.start)
    }
    pub fn finish(&mut self, origin: Bounds, p: Pt, window: Option<Window>) -> Result<Target, Code> {
        let press = self.press.take().ok_or(Code::Cancelled)?;
        match self.mode {
            Mode::Window => {
                window.filter(|w| Some(*w) == press.window).map(Target::Window).ok_or(Code::WindowFailed)
            }
            Mode::Monitor if !BoxPx::screen(origin).contains(p) => Err(Code::InvalidSelection),
            Mode::Monitor => Ok(Target::Screen(
                press.index,
                Pixels { x: 0, y: 0, width: origin.width, height: origin.height },
            )),
            Mode::Area => {
                let x = |p: Pt| f64::from(p.x) - f64::from(origin.x);
                let y = |p: Pt| f64::from(p.y) - f64::from(origin.y);
                let pixels =
                    origin.region(Rect { x1: x(press.start), y1: y(press.start), x2: x(p), y2: y(p) }, 1.)?;
                Ok(Target::Screen(press.index, pixels))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const B: Bounds = Bounds { x: -1920, y: -180, width: 1920, height: 1080 };
    const P: Pt = Pt { x: -18, y: 110 };
    const Q: Pt = Pt { x: -410, y: -5 };
    #[test]
    #[ignore = "Enumerates the current Windows monitors without reading desktop pixels"]
    fn physical_monitor_geometry() {
        use crate::platform::capture;
        use windows_sys::Win32::UI::HiDpi::{
            SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        };
        // SAFETY: the context is local to this disposable test thread. No system settings change.
        std::thread::spawn(|| {
            let prior = unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            assert!(!prior.is_null());
            let screens = capture::screens().unwrap();
            for (i, screen) in screens.iter().enumerate() {
                let b = screen.bounds;
                let rect = BoxPx::screen(b);
                let a = Pt { x: b.x + 1, y: b.y + 1 };
                let z = Pt { x: rect.right - 1, y: rect.bottom - 1 };
                let mut picker = Picker::default();
                for (from, to) in [(a, z), (z, a)] {
                    picker.down(i, from, None).unwrap();
                    let expected = Pixels { x: 1, y: 1, width: b.width - 2, height: b.height - 2 };
                    assert_eq!(picker.finish(b, to, None), Ok(Target::Screen(i, expected)));
                }
                picker.set_mode(Mode::Monitor);
                picker.down(i, a, None).unwrap();
                let full = Pixels { x: 0, y: 0, width: b.width, height: b.height };
                assert_eq!(picker.finish(b, z, None), Ok(Target::Screen(i, full)));
                for other in &screens {
                    let point = Pt { x: other.bounds.x, y: other.bounds.y };
                    if !rect.contains(point) {
                        picker.down(i, a, None).unwrap();
                        assert_eq!(picker.finish(b, point, None), Err(Code::InvalidSelection));
                    }
                }
                eprintln!("screen {i}: {}x{} scale {:.2}", b.width, b.height, screen.scale);
            }
            capture::verify_layout(&screens, &capture::screens().unwrap()).unwrap();
        })
        .join()
        .unwrap();
    }

    #[test]
    fn reversed_drag_uses_only_device_pixels_on_its_own_monitor() {
        for (a, b) in [(P, Q), (Q, P)] {
            let mut picker = Picker::default();
            picker.down(2, a, None).unwrap();
            picker.set_mode(Mode::Monitor);
            assert_eq!(picker.mode, Mode::Area);
            assert_eq!(
                picker.finish(B, b, None),
                Ok(Target::Screen(2, Pixels { x: 1510, y: 175, width: 392, height: 115 }))
            );
            assert_eq!(picker.finish(B, b, None), Err(Code::Cancelled));
        }
        let mut picker = Picker::default();
        picker.down(0, P, None).unwrap();
        assert_eq!(picker.finish(B, P, None), Err(Code::InvalidSelection));
        picker.down(0, P, None).unwrap();
        assert_eq!(
            picker.finish(B, Pt { x: 86, y: 124 }, None),
            Ok(Target::Screen(0, Pixels { x: 1902, y: 290, width: 18, height: 14 }))
        );
    }
    #[test]
    fn monitor_requires_a_separate_click_and_rejects_cross_monitor_release() {
        let mut picker = Picker::default();
        picker.set_mode(Mode::Monitor);
        assert_eq!(picker.finish(B, P, None), Err(Code::Cancelled));
        picker.down(1, P, None).unwrap();
        assert_eq!(picker.down(2, P, None), Err(Code::Busy));
        assert_eq!(picker.finish(B, Pt { x: 0, y: 4 }, None), Err(Code::InvalidSelection));
        picker.down(1, P, None).unwrap();
        assert_eq!(
            picker.finish(B, Q, None),
            Ok(Target::Screen(1, Pixels { x: 0, y: 0, width: 1920, height: 1080 }))
        );
        assert_eq!(Picker::default().mode, Mode::Area);
    }
    #[test]
    fn changing_or_losing_the_window_never_selects_a_screen() {
        let mut picker = Picker::default();
        picker.set_mode(Mode::Window);
        let w = Window { handle: 41, process: 4, thread: 8, rect: BoxPx::screen(B) };
        assert_eq!(picker.down(0, P, None), Err(Code::WindowFailed));
        for changed in [
            None,
            Some(Window { handle: 42, ..w }),
            Some(Window { process: 5, ..w }),
            Some(Window { thread: 9, ..w }),
            Some(Window { rect: BoxPx::between(P, Q), ..w }),
        ] {
            picker.down(0, P, Some(w)).unwrap();
            assert_eq!(picker.finish(B, P, changed), Err(Code::WindowFailed));
        }
        picker.down(0, P, Some(w)).unwrap();
        assert_eq!(picker.finish(B, P, Some(w)), Ok(Target::Window(w)));
    }
}
