//! Windows 시험판 전용 메시지 루프. 트레이 아이콘과 전역 키를 등록한 스레드에서 해제한다.
use super::{Action, Signal};
use crate::{
    domain::{launch::Launch, Code},
    preferences::{Key, Preferences, Shortcut},
};
use iced::futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use std::sync::{Arc, Mutex};
use std::{ptr::null_mut, sync::mpsc, thread, time::Duration};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND},
        System::Threading::CreateMutexW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const NAME: *const u16 = w!("SnapperDrop.Iced.006.Windows");
const CAPTURE: u32 = WM_APP + 11;
const RECENT: u32 = WM_APP + 12;
const REBIND: u32 = WM_APP + 13;
const STOP: u32 = WM_APP + 14;
const PRINT: u32 = WM_APP + 15;
const RETRY_TRAY: usize = 1;

#[derive(Default)]
struct Requests {
    binding: Option<(usize, Shortcut)>,
    print: Option<(u64, bool)>,
}
type Request = Arc<Mutex<Requests>>;

#[derive(Clone, Copy, Debug)]
pub(crate) struct PrintResult {
    pub ticket: u64,
    pub enable: bool,
    pub active: Option<i32>,
    pub release_failed: bool,
}

#[derive(Default)]
struct PrintKey {
    active: Option<i32>,
    generation: i32,
}

impl PrintKey {
    fn change(&mut self, window: HWND, ticket: u64, enable: bool) -> PrintResult {
        // SAFETY: This thread owns the window and all registrations. IDs 1..8
        // stay reserved for the configurable shortcuts. Ignore stale WM_HOTKEYs.
        unsafe {
            let release_failed = self.active.is_some_and(|id| UnregisterHotKey(window, id) == 0);
            if !release_failed {
                self.active = None;
                if enable {
                    self.generation = self.generation % (0xbfff - 8) + 1;
                    let id = self.generation + 8;
                    if RegisterHotKey(window, id, MOD_NOREPEAT, VK_SNAPSHOT as u32) != 0 {
                        self.active = Some(id);
                    }
                }
            }
            PrintResult {
                ticket,
                enable,
                active: self.active,
                release_failed,
            }
        }
    }

    fn matches(&self, id: usize, payload: isize) -> bool {
        self.active.is_some_and(|key| key as usize == id)
            && (payload as u32 & !MOD_NOREPEAT) == (VK_SNAPSHOT as u32) << 16
    }
}

pub struct Desktop {
    request: Request,
    address: isize,
    worker: Option<thread::JoinHandle<()>>,
    pub tray: bool,
    pub keys: [bool; 4],
    pub print: Option<i32>,
}

impl Desktop {
    pub fn set_print(&self, ticket: u64, enable: bool) -> bool {
        let Ok(mut slot) = self.request.lock() else {
            return false;
        };
        if slot.print.is_some() {
            return false;
        }
        slot.print = Some((ticket, enable));
        // SAFETY: Only a wake-up message. The request never comes from window data.
        if unsafe { PostMessageW(self.address as HWND, PRINT, 0, 0) } == 0 {
            slot.print = None;
            return false;
        }
        true
    }

    pub fn rebind(&self, index: usize, key: Shortcut) -> bool {
        let Ok(mut slot) = self.request.lock() else {
            return false;
        };
        if index >= 4
            || slot.binding.is_some()
            || (!key.valid(true) && !(index >= 2 && key == Shortcut::NONE))
        {
            return false;
        }
        slot.binding = Some((index, key));
        // SAFETY: The message only wakes the owner. No key data comes from window messages.
        if unsafe { PostMessageW(self.address as HWND, REBIND, 0, 0) } == 0 {
            slot.binding = None;
            return false;
        }
        true
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        // SAFETY: 종료 메시지에는 포인터가 없고 창은 소유 스레드에서 파괴한다.
        let posted = unsafe { PostMessageW(self.address as HWND, STOP, 0, 0) };
        if posted != 0 {
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
}

struct Owner(HANDLE);
impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: CreateMutexW로 얻은 단일 참조를 반환한다.
        unsafe {
            CloseHandle(self.0);
        }
    }
}

type Ready = (isize, bool, [bool; 4], Option<i32>);
type Reply = mpsc::SyncSender<Result<Option<Ready>, Code>>;

pub fn connect(
    first: Launch,
    prefs: Preferences,
) -> Result<Option<(Desktop, UnboundedReceiver<Signal>)>, Code> {
    let (events, stream) = unbounded();
    let (signal, reply) = mpsc::sync_channel(1);
    let request = Request::default();
    let inbox = request.clone();
    let worker = thread::Builder::new()
        .name("snapper-menu".into())
        .spawn(move || {
            if let Err(code) = serve(first, &events, &signal, prefs, inbox) {
                let _ = signal.try_send(Err(code));
                let _ = events.unbounded_send(Signal::Disconnected);
            }
        })
        .map_err(|_| Code::WindowFailed)?;
    let Some((address, tray, keys, print)) = reply.recv().map_err(|_| Code::WindowFailed)?? else {
        let _ = worker.join();
        return Ok(None);
    };
    Ok(Some((
        Desktop {
            address,
            request,
            worker: Some(worker),
            tray,
            keys,
            print,
        },
        stream,
    )))
}

fn listen_tray(events: &UnboundedSender<Signal>) {
    let output = events.clone();
    // 누름과 놓기가 모두 전달된다. 버튼을 놓은 뒤에만 Iced 창을 열어 첫 클릭을 소비한다.
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left | MouseButton::Right,
            button_state: MouseButtonState::Up,
            position,
            ..
        } = event
        {
            let _ = output.unbounded_send(Signal::Tray {
                x: position.x as i32,
                y: position.y as i32,
            });
        }
    }));
}

fn register_tray() -> Option<TrayIcon> {
    let pixels = image::load_from_memory(include_bytes!("../../../icons/tray.png"))
        .ok()?
        .into_rgba8();
    let (w, h) = pixels.dimensions();
    let icon = Icon::from_rgba(pixels.into_raw(), w, h).ok()?;
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(false)
        .build()
        .ok()?;
    // tray-icon은 Explorer 등록 실패 시에도 창을 반환한다. 숨겨진 아이콘도
    // 위치 조회 없이 NIM_MODIFY 성공 여부로 실제 등록을 확인할 수 있다.
    tray.set_tooltip(Some("SnapperDrop")).ok()?;
    Some(tray)
}

fn bind(window: HWND, id: i32, shortcut: Shortcut) -> bool {
    if !shortcut.valid(true) {
        return false;
    }
    let vk = match shortcut.key {
        Key::Character(c) => c as u32,
        Key::Function(n) => u32::from(VK_F1) + u32::from(n) - 1,
    };
    let mut flags = MOD_NOREPEAT;
    if shortcut.primary {
        flags |= MOD_CONTROL;
    }
    if shortcut.alt {
        flags |= MOD_ALT;
    }
    if shortcut.shift {
        flags |= MOD_SHIFT;
    }
    // SAFETY: registration and cleanup run on the thread owning this HWND.
    unsafe { RegisterHotKey(window, id, flags, vk) != 0 }
}

// Use a spare ID first so a conflict never discards the working binding.
fn replace(window: HWND, id: &mut i32, active: bool, shortcut: Shortcut) -> bool {
    if shortcut == Shortcut::NONE {
        // SAFETY: this thread owns only the registered ID being removed.
        return !active || unsafe { UnregisterHotKey(window, *id) != 0 };
    }
    let next = if *id <= 4 { *id + 4 } else { *id - 4 };
    if !bind(window, next, shortcut) {
        return false;
    }
    // SAFETY: Both IDs belong to this worker's message-only window.
    unsafe {
        if active && UnregisterHotKey(window, *id) == 0 {
            UnregisterHotKey(window, next);
            return false;
        }
    }
    *id = next;
    true
}

fn serve(
    first: Launch,
    events: &UnboundedSender<Signal>,
    reply: &Reply,
    prefs: Preferences,
    request: Request,
) -> Result<(), Code> {
    // SAFETY: Local 네임스페이스에서 현재 로그인 세션만 대상으로 한다.
    // 고정된 문자열과 정수 메시지만 사용하고 타 프로세스 메모리를 참조하지 않는다.
    unsafe {
        let handle = CreateMutexW(null_mut(), 0, w!("Local\\SnapperDrop.Iced.006.Windows"));
        let already = GetLastError() == ERROR_ALREADY_EXISTS;
        if handle.is_null() {
            return Err(Code::WindowFailed);
        }
        let _owner = Owner(handle);
        if already {
            let Some(first) = first.forward() else {
                let _ = reply.send(Ok(None));
                return Ok(());
            };
            for _ in 0..100 {
                let window = FindWindowExW(HWND_MESSAGE, null_mut(), w!("STATIC"), NAME);
                let message = if first == Action::Capture { CAPTURE } else { RECENT };
                if !window.is_null() && PostMessageW(window, message, 0, 0) != 0 {
                    let _ = reply.send(Ok(None));
                    return Ok(());
                }
                thread::sleep(Duration::from_millis(20));
            }
            return Err(Code::WindowFailed);
        }
        let window = CreateWindowExW(
            0,
            w!("STATIC"),
            NAME,
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if window.is_null() {
            return Err(Code::WindowFailed);
        }
        listen_tray(events);
        let mut icon = register_tray();
        if icon.is_none() {
            SetTimer(window, RETRY_TRAY, 2000, None);
        }
        let mut ids = [1, 2, 3, 4];
        let mut keys = std::array::from_fn(|i| bind(window, ids[i], prefs.global()[i]));
        let mut print = PrintKey::default();
        if prefs.print_screen_enabled {
            print.change(window, 0, true);
        }
        let mut normal = false;
        if reply
            .send(Ok(Some((window as isize, icon.is_some(), keys, print.active))))
            .is_ok()
        {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd == window {
                    let signal = match (msg.message, msg.wParam) {
                        (CAPTURE, _) => Signal::Invoke(Action::Capture),
                        (RECENT, _) => Signal::Invoke(Action::Recent),
                        (WM_TIMER, RETRY_TRAY) if icon.is_none() => {
                            icon = register_tray();
                            if icon.is_none() {
                                continue;
                            }
                            KillTimer(window, RETRY_TRAY);
                            Signal::TrayReady
                        }
                        (WM_HOTKEY, id) if keys[0] && id == ids[0] as usize => {
                            Signal::Hotkey(Action::Capture)
                        }
                        (WM_HOTKEY, id) if keys[1] && id == ids[1] as usize => Signal::Hotkey(Action::Recent),
                        (WM_HOTKEY, id) if keys[2] && id == ids[2] as usize => Signal::Video(false),
                        (WM_HOTKEY, id) if keys[3] && id == ids[3] as usize => Signal::Video(true),
                        (WM_HOTKEY, id) if print.matches(id, msg.lParam) => Signal::PrintScreen(id as i32),
                        (PRINT, _) => {
                            let Some((ticket, enable)) = request.lock().ok().and_then(|mut r| r.print.take())
                            else {
                                continue;
                            };
                            Signal::PrintResult(print.change(window, ticket, enable))
                        }
                        (REBIND, _) => {
                            let Some((i, key)) = request.lock().ok().and_then(|mut r| r.binding.take())
                            else {
                                continue;
                            };
                            let ok = replace(window, &mut ids[i], keys[i], key);
                            if ok {
                                keys[i] = key != Shortcut::NONE;
                            }
                            Signal::Rebound(ok)
                        }
                        (STOP, _) => {
                            normal = true;
                            break;
                        }
                        _ => continue,
                    };
                    if events.unbounded_send(signal).is_err() {
                        break;
                    }
                } else {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        print.change(window, 0, false);
        for id in ids {
            UnregisterHotKey(window, id);
        }
        drop(icon);
        DestroyWindow(window);
        if normal {
            Ok(())
        } else {
            Err(Code::WindowFailed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_current_unmodified_snapshot_is_delivered() {
        let key = PrintKey {
            active: Some(8),
            generation: 4,
        };
        let msg = (VK_SNAPSHOT as isize) << 16;
        assert!(key.matches(8, msg));
        for modifier in [MOD_WIN, MOD_ALT, MOD_SHIFT, MOD_CONTROL] {
            assert!(!key.matches(8, msg | modifier as isize));
        }
        assert!(!key.matches(7, msg));
        assert!(!key.matches(8, (VK_F1 as isize) << 16));
        assert!(!PrintKey::default().matches(8, msg));
    }

    #[test]
    #[ignore = "Temporarily attempts Print Screen registration on a test thread"]
    fn print_screen_conflict_and_release_preserve_the_first_owner() {
        let mut first = PrintKey::default();
        let mut other = PrintKey::default();
        other.generation = 100;
        let win = null_mut();
        let result = first.change(win, 1, true);
        if result.active.is_none() {
            println!("Print Screen unavailable on this desktop");
            return;
        }
        assert!(other.change(win, 2, true).active.is_none());
        assert!(first.change(win, 3, false).active.is_none());
        assert!(other.change(win, 4, true).active.is_some());
        assert!(other.change(win, 5, false).active.is_none());
        println!("Print Screen registration, conflict, retry and release observed");
    }

    #[test]
    #[ignore = "Temporarily registers Ctrl+Alt+Shift+F5/F6 on the test thread"]
    fn conflicting_hotkey_keeps_the_previous_registration() {
        let a = Shortcut {
            alt: true,
            key: Key::Function(5),
            ..Preferences::default().capture
        };
        let b = Shortcut {
            key: Key::Function(6),
            ..a
        };
        let mut id = 1;
        let window = null_mut();
        // With no HWND, Windows binds the test thread. The loop is not running.
        assert!(bind(window, id, a));
        assert!(bind(window, 2, b));
        assert!(!replace(window, &mut id, true, b));
        assert_eq!(id, 1);
        assert!(!bind(window, 4, a));
        // SAFETY: Only touch IDs registered on this thread.
        unsafe {
            assert_ne!(UnregisterHotKey(window, 2), 0);
            assert!(replace(window, &mut id, true, b));
            assert!(bind(window, 2, a));
            assert_ne!(UnregisterHotKey(window, 2), 0);
            assert_ne!(UnregisterHotKey(window, id), 0);
        }
    }
}
