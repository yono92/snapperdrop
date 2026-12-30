//! Windows 시험판 전용 메시지 루프. 트레이 아이콘과 전역 키를 등록한 스레드에서 해제한다.
use super::{Action, Signal};
use crate::domain::Code;
use iced::futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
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
const RETRY: u32 = WM_APP + 13;
const STOP: u32 = WM_APP + 14;

pub struct Desktop {
    address: isize,
    worker: Option<thread::JoinHandle<()>>,
    pub tray: bool,
    pub keys: [Option<&'static str>; 2],
}

impl Desktop {
    pub fn retry(&self, action: Action) {
        // SAFETY: 이 루프가 소유한 메시지 전용 창에 고정된 동작 번호만 보낸다.
        unsafe {
            PostMessageW(self.address as HWND, RETRY, usize::from(action == Action::Recent), 0);
        }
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

type Ready = (isize, bool, [Option<&'static str>; 2]);
type Reply = mpsc::SyncSender<Result<Option<Ready>, Code>>;

pub fn connect(first: Action) -> Result<Option<(Desktop, UnboundedReceiver<Signal>)>, Code> {
    let (events, stream) = unbounded();
    let (signal, reply) = mpsc::sync_channel(1);
    let worker = thread::Builder::new()
        .name("snapper-menu".into())
        .spawn(move || {
            if let Err(code) = serve(first, &events, &signal) {
                let _ = signal.try_send(Err(code));
                let _ = events.unbounded_send(Signal::Disconnected);
            }
        })
        .map_err(|_| Code::WindowFailed)?;
    let Some((address, tray, keys)) = reply.recv().map_err(|_| Code::WindowFailed)?? else {
        let _ = worker.join();
        return Ok(None);
    };
    Ok(Some((Desktop { address, worker: Some(worker), tray, keys }, stream)))
}

fn tray(events: &UnboundedSender<Signal>) -> Option<TrayIcon> {
    let pixels = image::load_from_memory(include_bytes!("../../../icons/tray.png")).ok()?.into_rgba8();
    let (w, h) = pixels.dimensions();
    let icon = Icon::from_rgba(pixels.into_raw(), w, h).ok()?;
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
            let _ = output.unbounded_send(Signal::Tray { x: position.x as i32, y: position.y as i32 });
        }
    }));
    TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("SnapperDrop 시험판")
        .with_menu_on_left_click(false)
        .with_menu_on_right_click(false)
        .build()
        .ok()
}

fn bind(window: HWND, index: usize, fallback: bool) -> Option<&'static str> {
    let (key, label) = match (index, fallback) {
        (0, false) => (VK_F9, "Ctrl+Shift+F9"),
        (1, false) => (VK_F10, "Ctrl+Shift+F10"),
        (0, true) => (VK_F7, "Ctrl+Shift+F7"),
        (1, true) => (VK_F8, "Ctrl+Shift+F8"),
        _ => return None,
    };
    // SAFETY: 같은 스레드가 만든 창에만 할당하며 자동 반복은 받지 않는다.
    let ok = unsafe {
        RegisterHotKey(window, 1 + index as i32, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, key.into())
    };
    (ok != 0).then_some(label)
}

fn serve(first: Action, events: &UnboundedSender<Signal>, reply: &Reply) -> Result<(), Code> {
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
        let icon = tray(events);
        let mut keys = [bind(window, 0, false), bind(window, 1, false)];
        let mut attempted = [false; 2];
        let mut normal = false;
        if reply.send(Ok(Some((window as isize, icon.is_some(), keys)))).is_ok() {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd == window {
                    let signal = match (msg.message, msg.wParam) {
                        (CAPTURE, _) | (WM_HOTKEY, 1) => Signal::Invoke(Action::Capture),
                        (RECENT, _) | (WM_HOTKEY, 2) => Signal::Invoke(Action::Recent),
                        (RETRY, i) if i < 2 && keys[i].is_none() && !attempted[i] => {
                            attempted[i] = true;
                            keys[i] = bind(window, i, true);
                            Signal::Keys(keys)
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
        UnregisterHotKey(window, 1);
        UnregisterHotKey(window, 2);
        drop(icon);
        DestroyWindow(window);
        if normal {
            Ok(())
        } else {
            Err(Code::WindowFailed)
        }
    }
}
