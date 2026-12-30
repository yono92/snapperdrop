//! Wayland에서는 포털이 실제로 반환한 키만 등록 상태로 표시한다.
use crate::{
    app::desktop::{invoke, keys},
    domain::launch::{Action, Key, KeyState},
};
use ashpd::{
    desktop::{
        global_shortcuts::{Activated, GlobalShortcuts, NewShortcut, Shortcut, ShortcutsChanged},
        ResponseError,
    },
    Error, PortalError,
};
use futures_util::{pin_mut, stream, StreamExt};
use tauri::AppHandle;

enum Signal { Press(Activated), Rebind(ShortcutsChanged), Closed }

fn bindings(app: &AppHandle, shortcuts: &[Shortcut]) {
    let lookup = |id: &str| {
        shortcuts.iter().find(|s| s.id() == id)
            .map(|s| Key::active(s.trigger_description()))
            .unwrap_or_else(|| Key::state(KeyState::Unavailable))
    };
    keys(app, lookup("capture"), lookup("recent"));
}

fn failure(error: Error) -> KeyState {
    match error {
        Error::Response(ResponseError::Cancelled)
        | Error::Portal(PortalError::NotAllowed(_) | PortalError::Cancelled(_)) => KeyState::Denied,
        _ => KeyState::Unavailable,
    }
}

async fn session(app: &AppHandle) -> Result<(), KeyState> {
    let portal = GlobalShortcuts::new().await.map_err(failure)?;
    let session = portal.create_session(Default::default()).await.map_err(failure)?;
    // Session의 공개 직렬화 형식은 D-Bus 객체 경로다. 다른 세션 신호는 무시한다.
    let identity = serde_json::to_value(&session).map_err(|_| KeyState::Unavailable)?;
    let name = identity.as_str().ok_or(KeyState::Unavailable)?;
    let presses = portal.receive_activated().await.map_err(failure)?.map(Signal::Press);
    let changes = portal.receive_shortcuts_changed().await.map_err(failure)?.map(Signal::Rebind);
    let closed = session.receive_closed().await.map_err(failure)?.map(|_| Signal::Closed);
    let signals = stream::select(presses, stream::select(changes, closed));
    pin_mut!(signals);

    let requested = [
        NewShortcut::new("capture", "영역 캡처").preferred_trigger("CTRL+SHIFT+F9"),
        NewShortcut::new("recent", "최근 캡처 열기").preferred_trigger("CTRL+SHIFT+F10"),
    ];
    let result = portal.bind_shortcuts(&session, &requested, None, Default::default())
        .await.and_then(|r| r.response());
    let answer = match result {
        Ok(answer) => answer,
        Err(error) => {
            let _ = session.close().await;
            return Err(failure(error));
        }
    };
    bindings(app, answer.shortcuts());
    while let Some(signal) = signals.next().await {
        match signal {
            Signal::Press(press) if press.session_handle().as_str() == name => {
                match press.shortcut_id() {
                    "capture" => invoke(app, Action::Capture),
                    "recent" => invoke(app, Action::Recent),
                    _ => (),
                }
            }
            Signal::Rebind(event) if event.session_handle().as_str() == name => {
                bindings(app, event.shortcuts());
            }
            Signal::Closed => break,
            _ => (),
        }
    }
    Ok(())
}

pub async fn listen(app: &AppHandle) {
    let state = session(app).await.err().unwrap_or(KeyState::Closed);
    keys(app, Key::state(state), Key::state(state));
}
