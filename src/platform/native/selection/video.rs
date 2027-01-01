mod focus;
use super::*;
use crate::storage::video::{Movie, Session};
use std::{path::Path, sync::Arc};
use windows_sys::Win32::System::StationsAndDesktops::*;

use crate::storage::video::effects::{Focus, Gesture, Overlay, Pointer};

// Read only approved combinations, and only after verifying the focus. Never
// register a keyboard hook or request typed characters, titles or field values.
fn keys(mut down: impl FnMut(u16) -> bool) -> Option<Gesture> {
    use Gesture::*;
    if [VK_SHIFT, VK_LWIN, VK_RWIN].into_iter().any(&mut down) {
        return None;
    }
    let ctrl = down(VK_CONTROL);
    let alt = down(VK_MENU);
    let candidates: &[(u16, Gesture)] = match (ctrl, alt) {
        (true, true) => return None, // AltGr
        (true, false) => &[
            (VK_C, Copy),
            (VK_V, Paste),
            (VK_Z, Undo),
            (VK_X, Cut),
            (VK_Y, Redo),
            (VK_A, SelectAll),
            (VK_S, Save),
            (VK_F, Find),
        ],
        (false, true) => &[(VK_LEFT, Back), (VK_RIGHT, Forward)],
        _ => &[
            (VK_RETURN, Enter),
            (VK_ESCAPE, Esc),
            (VK_TAB, Tab),
            (VK_LEFT, Left),
            (VK_RIGHT, Right),
            (VK_UP, Up),
            (VK_DOWN, Down),
        ],
    };
    let mut matches = candidates.iter().filter(|(k, _)| down(*k));
    let key = matches.next()?.1;
    matches.next().is_none().then_some(key)
}

fn allowed(name: &str) -> bool {
    matches!(
        name,
        "SysListView32" | "SysTreeView32" | "ListBox" | "SysTabControl32" | "ToolbarWindow32" | "Button"
    )
}

fn navigation(
    window: Option<isize>,
    bounds: RECT,
    inspector: &mut Option<focus::Inspector>,
) -> Option<Focus> {
    // SAFETY: inspect the active native control without reading its contents.
    unsafe {
        let active = GetForegroundWindow();
        if active.is_null() || window.is_some_and(|h| h != active as isize) {
            return None;
        }
        let mut pid = 0;
        let thread = GetWindowThreadProcessId(active, &mut pid);
        let mut info = GUITHREADINFO {
            cbSize: size_of::<GUITHREADINFO>() as u32,
            ..Default::default()
        };
        if pid == std::process::id()
            || thread == 0
            || GetGUIThreadInfo(thread, &mut info) == 0
            || info.hwndActive != active
            || !info.hwndCaret.is_null()
            || info.hwndFocus.is_null()
            || GetAncestor(info.hwndFocus, GA_ROOT) != active
        {
            return None;
        }
        let hwnd = info.hwndFocus;
        if GetWindowThreadProcessId(hwnd, null_mut()) != thread || IsWindowVisible(hwnd) == 0 {
            return None;
        }
        let mut buf = [0u16; 48];
        let n = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        let class = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
        let standard = allowed(&class);
        if standard && window.is_none() {
            let mut r = RECT::default();
            if GetWindowRect(hwnd, &mut r) == 0
                || r.left < bounds.left
                || r.top < bounds.top
                || r.right > bounds.right
                || r.bottom > bounds.bottom
                || r.left >= r.right
                || r.top >= r.bottom
            {
                return None;
            }
        }
        let id = if standard {
            hwnd as u64
        } else {
            inspector.as_mut()?.id(pid, bounds)?
        };
        let gesture = keys(|key| GetAsyncKeyState(key.into()) < 0);
        if !standard && gesture.is_some() && inspector.as_mut()?.id(pid, bounds)? != id {
            return None;
        }
        if GetForegroundWindow() != active
            || GetGUIThreadInfo(thread, &mut info) == 0
            || info.hwndFocus != hwnd
            || !info.hwndCaret.is_null()
        {
            return None;
        }
        Some(Focus { id, gesture })
    }
}

fn mouse(window: Option<isize>, x: i32, y: i32, buttons: bool) -> Option<Pointer> {
    // SAFETY: inspect a pointer over the selected application only.
    unsafe {
        let mut point = POINT::default();
        if GetCursorPos(&mut point) == 0 {
            return None;
        }
        let hwnd = GetAncestor(WindowFromPoint(point), GA_ROOT);
        let mut pid = 0;
        if hwnd.is_null()
            || GetWindowThreadProcessId(hwnd, &mut pid) == 0
            || pid == std::process::id()
            || window.is_some_and(|h| h != hwnd as isize)
        {
            return None;
        }
        Some(Pointer {
            x: point.x - x,
            y: point.y - y,
            left: buttons && GetAsyncKeyState(VK_LBUTTON.into()) < 0,
            right: buttons && GetAsyncKeyState(VK_RBUTTON.into()) < 0,
        })
    }
}

fn unlocked() -> bool {
    // SAFETY: inspect the current input desktop without switching desktops.
    unsafe {
        let handle = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS);
        if handle.is_null() {
            return false;
        }
        let mut name = [0u16; 64];
        let ok = GetUserObjectInformationW(
            handle,
            UOI_NAME,
            name.as_mut_ptr().cast(),
            size_of_val(&name) as u32,
            null_mut(),
        );
        CloseDesktop(handle);
        ok != 0
            && String::from_utf16_lossy(&name[..name.iter().position(|&ch| ch == 0).unwrap_or(64)])
                .eq_ignore_ascii_case("default")
    }
}

pub(crate) fn video(
    lang: crate::i18n::Language,
    target: super::super::CaptureTarget,
    session: &Session,
    dir: &Path,
) -> Result<Arc<Movie>, Code> {
    use super::super::CaptureTarget;
    // SAFETY: only this short-lived picker/recording thread changes its DPI mode.
    if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null() {
        return Err(Code::DisplayChanged);
    }
    capture::wait_for_hide()?;
    let screens = capture::screens()?;
    SCENE.set(Scene {
        lang,
        ..Scene::default()
    });
    let mode = match target {
        CaptureTarget::Area => Mode::Area,
        CaptureTarget::Window => Mode::Window,
        CaptureTarget::Screen => Mode::Monitor,
    };
    let selected = choose(&screens, false, mode)?;
    capture::wait_for_hide()?;
    check_layout(&screens)?;
    record_selection(selected, screens, session, dir)
}

pub(super) fn record_selection(
    selected: Target,
    screens: Vec<Screen>,
    session: &Session,
    dir: &Path,
) -> Result<Arc<Movie>, Code> {
    let mut stream = None;
    let mut overlay = Overlay::default();
    let mut clean = None;
    let mut inspector = None;
    let mut attempted = false;
    let opt = &session.options;
    let enabled = opt.cursor || opt.clicks || opt.navigation;
    if let Target::Screen(_, p) = selected {
        if u64::from(p.width) * u64::from(p.height) > 9_000_000 {
            return Err(Code::InvalidSelection);
        }
    }
    session.capture(dir, move |live| {
        if !unlocked() {
            return Err(Code::PermissionDenied);
        }
        check_layout(&screens)?;
        if !live {
            stream = None;
            clean = None;
            overlay = Overlay::default();
            inspector = None;
            attempted = false;
            if let Target::Window(w) = selected {
                w.follow()?;
            }
            return Ok(None);
        }
        let (mut frame, x, y, window) = match selected {
            Target::Screen(i, p) => {
                let screen = screens.get(i).ok_or(Code::DisplayChanged)?;
                (
                    screen.read(p)?,
                    screen.bounds.x + p.x as i32,
                    screen.bounds.y + p.y as i32,
                    None,
                )
            }
            Target::Window(w) => {
                let current = w.follow()?;
                if stream.is_none() {
                    stream = Some(frame::Stream::start(current, !opt.cursor)?);
                }
                let next = stream.as_ref().unwrap().next()?;
                // WGC can stop sending frames on a static window. Re-render effects
                // on a clean copy so they animate and disappear without ghosting.
                let Some(img) = (if enabled {
                    if next.is_some() {
                        clean = next;
                    }
                    clean.clone()
                } else {
                    next
                }) else {
                    return Ok(None);
                };
                w.follow()?;
                (img, current.rect.left, current.rect.top, Some(w.handle))
            }
        };
        if !unlocked() {
            return Err(Code::PermissionDenied);
        }
        check_layout(&screens)?;
        if enabled {
            let bounds = RECT {
                left: x,
                top: y,
                right: x + frame.width() as i32,
                bottom: y + frame.height() as i32,
            };
            let pointer = if opt.cursor || opt.clicks {
                mouse(window, x, y, opt.clicks)
            } else {
                None
            };
            if opt.navigation && !attempted {
                inspector = focus::Inspector::new();
                attempted = true;
            }
            let focus = if opt.navigation {
                navigation(window, bounds, &mut inspector)
            } else {
                None
            };
            overlay.draw(&mut frame, opt, session.elapsed(), pointer, focus);
        }
        Ok(Some(frame))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_allowlist_never_requests_plain_text_or_altgr() {
        for control in [
            "Edit",
            "RichEdit20W",
            "Chrome_RenderWidgetHostHWND",
            "PasswordBox",
            "",
        ] {
            assert!(!allowed(control));
        }
        let mut queried = Vec::new();
        assert_eq!(
            keys(|k| {
                queried.push(k);
                false
            }),
            None
        );
        assert!(queried.iter().all(|k| !(VK_0..=VK_Z).contains(k)));
        let select = |held: &[u16]| keys(|k| held.contains(&k));
        for (key, g) in [
            (VK_C, Gesture::Copy),
            (VK_V, Gesture::Paste),
            (VK_Z, Gesture::Undo),
            (VK_X, Gesture::Cut),
            (VK_F, Gesture::Find),
        ] {
            assert_eq!(select(&[VK_CONTROL, key]), Some(g));
            assert_eq!(select(&[key]), None);
            assert_eq!(select(&[VK_CONTROL, VK_MENU, key]), None);
        }
        assert_eq!(select(&[VK_CONTROL, VK_SHIFT, VK_Z]), None);
        assert_eq!(select(&[VK_CONTROL, VK_C, VK_X]), None);
        assert_eq!(select(&[VK_LWIN, VK_LEFT]), None);
        assert_eq!(select(&[VK_TAB]), Some(Gesture::Tab));
        assert_eq!(select(&[VK_ESCAPE]), Some(Gesture::Esc));
        assert_eq!(select(&[VK_RETURN]), Some(Gesture::Enter));
        assert_eq!(select(&[VK_MENU, VK_RIGHT]), Some(Gesture::Forward));
    }
}
