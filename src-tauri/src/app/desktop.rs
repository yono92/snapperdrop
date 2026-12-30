use super::{capture, recent, Backend};
use crate::{
    domain::{
        launch::{Action, Key, KeyState, Launch, Status},
        Capture, Code,
    },
    platform,
};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

pub struct Desktop {
    launch: Mutex<Launch>,
    status: Mutex<Status>,
}

impl Desktop {
    pub fn new(first: Option<Action>) -> Self {
        Self {
            launch: Mutex::new(Launch::new(first)),
            status: Mutex::new(Status::new(platform::capture::wayland())),
        }
    }

    pub fn status(&self) -> Result<Status, Code> {
        self.status.lock().map(|s| s.clone()).map_err(|_| Code::WindowFailed)
    }
}

fn dispatch(app: &AppHandle, action: Action) -> Result<(), Code> {
    match action {
        Action::Capture => capture::begin(app, Capture::New {}).map(|_| ()),
        Action::Recent => recent(app, None),
    }
}

pub fn invoke(app: &AppHandle, action: Action) {
    let Some(desktop) = app.try_state::<Desktop>() else { return; };
    let accepted = desktop.launch.lock().ok().and_then(|mut boot| boot.request(action));
    if let Some(action) = accepted {
        let _ = dispatch(app, action);
    }
}

pub fn ready(app: &AppHandle) -> Result<(), Code> {
    let desktop = app.state::<Desktop>();
    let pending = desktop.launch.lock().map_err(|_| Code::WindowFailed)?.ready();
    #[cfg(all(windows, target_arch = "x86_64"))]
    super::update::ready(app);
    if let Some(action) = pending { dispatch(app, action)?; }
    Ok(())
}

#[cfg(all(windows, target_arch = "x86_64"))]
pub fn prepare_updates(app: &AppHandle) -> bool {
    let restart = super::update::prepare(app);
    let desktop = app.state::<Desktop>();
    if let Ok(mut status) = desktop.status.lock() { status.updates = super::update::enabled(app); }
    if restart {
        if let Ok(mut launch) = desktop.launch.lock() { launch.suppress_startup(); }
    }
    restart
}

pub fn watch_startup(app: AppHandle) {
    // --capture로 시작한 창이 초기화 오류로 계속 숨겨져 있지 않도록 한다.
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(12));
        let Some(state) = app.try_state::<Desktop>() else { return; };
        let late = state.launch.lock().is_ok_and(|mut boot| boot.cancel_delayed_capture());
        if late { let _ = super::reveal(&app, false, None); }
    });
}

pub fn hide(card: &WebviewWindow) -> Result<(), Code> {
    let status = card.state::<Desktop>().status()?;
    // AppIndicator 생성만으로 Linux에서 메뉴가 보인다고 보장할 수 없다.
    let result = if cfg!(target_os = "linux") || !status.tray {
        card.minimize()
    } else {
        card.hide()
    };
    result.map_err(|_| Code::WindowFailed)
}

pub fn quit(app: &AppHandle) -> Result<(), Code> {
    app.state::<Backend>().lock()?.begin_quit()?;
    app.exit(0);
    Ok(())
}

fn changed(app: &AppHandle) {
    let _ = app.emit_to("card", "desktop-changed", ());
}

pub fn keys(app: &AppHandle, capture: Key, recent: Key) {
    let desktop = app.state::<Desktop>();
    if let Ok(mut status) = desktop.status.lock() {
        status.capture = capture;
        status.recent = recent;
    }
    changed(app);
}

pub fn alternative(app: &AppHandle, action: Action) -> Result<(), Code> {
    let desktop = app.state::<Desktop>();
    desktop.status.lock().map_err(|_| Code::WindowFailed)?.retry(action)?;
    let next = platform::desktop::register(app, action, true);
    *desktop.status.lock().map_err(|_| Code::WindowFailed)?.key(action) = next;
    changed(app);
    Ok(())
}

pub fn install(app: &AppHandle) {
    let tray = platform::desktop::tray(app).is_ok();
    if let Ok(mut status) = app.state::<Desktop>().status.lock() { status.tray = tray; }

    #[cfg(target_os = "linux")]
    if platform::capture::wayland() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            platform::shortcuts::listen(&app).await;
        });
        return;
    }

    if app.plugin(tauri_plugin_global_shortcut::Builder::new().build()).is_ok() {
        let capture = platform::desktop::register(app, Action::Capture, false);
        let recent = platform::desktop::register(app, Action::Recent, false);
        keys(app, capture, recent);
    } else {
        let absent = Key::state(KeyState::Unavailable);
        keys(app, absent.clone(), absent);
    }
}
