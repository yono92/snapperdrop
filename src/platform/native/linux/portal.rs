use super::{Action, Code, Events, Labels, Preferences, Signal};
use ashpd::{
    desktop::{
        global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut},
        screenshot::{AvailableTargets, ScreenshotOptions, ScreenshotProxy},
        ResponseError,
    },
    Error, PortalError,
};
use iced::futures::StreamExt;
use std::{ffi::OsString, os::unix::ffi::OsStringExt, path::PathBuf};
use tokio::sync::mpsc;

fn fault(error: Error) -> Code {
    match error {
        Error::Response(ResponseError::Cancelled) | Error::Portal(PortalError::Cancelled(_)) => {
            Code::Cancelled
        }
        Error::Portal(PortalError::NotAllowed(_)) => Code::PermissionDenied,
        Error::PortalNotFound(_) | Error::RequiresVersion(..) => Code::AreaUnavailable,
        _ => Code::CaptureFailed,
    }
}

fn local_path(uri: &str) -> Result<PathBuf, Code> {
    let local = uri
        .strip_prefix("file://")
        .filter(|s| s.starts_with('/') && !s.starts_with("//") && !s.contains(['?', '#']))
        .ok_or(Code::CaptureFailed)?;
    let bytes = percent_encoding::percent_decode_str(local).collect::<Vec<_>>();
    if bytes.contains(&0) || bytes.starts_with(b"//") {
        return Err(Code::CaptureFailed);
    }
    Ok(OsString::from_vec(bytes).into())
}

fn area_supported(version: u32, targets: AvailableTargets) -> bool {
    version >= 3 && targets.contains(AvailableTargets::AREA)
}

async fn request() -> Result<PathBuf, Code> {
    // Don't leave a cached portal connection tied to this short-lived worker runtime.
    let bus = ashpd::zbus::Connection::session().await.map_err(|_| Code::AreaUnavailable)?;
    let proxy = ScreenshotProxy::with_connection(bus).await.map_err(|e| match e {
        Error::Zbus(_) => Code::AreaUnavailable,
        _ => fault(e),
    })?;
    if !area_supported(proxy.version(), proxy.available_targets().await.map_err(fault)?) {
        return Err(Code::AreaUnavailable);
    }
    let options = ScreenshotOptions::default().set_target(AvailableTargets::AREA);
    let response = proxy.screenshot(None, options).await.map_err(fault)?.response().map_err(fault)?;
    local_path(response.uri().as_str())
}

pub(super) fn capture() -> Result<image::RgbaImage, Code> {
    let path = super::runtime()?.block_on(request())?;
    super::unix::read_png(&path)
}

const IDS: [&str; 2] = ["capture", "recent"];

fn publish(shortcuts: &[Shortcut], labels: &Labels, tx: &Events) {
    let mut names = [String::new(), String::new()];
    for shortcut in shortcuts {
        if let Some(i) = IDS.iter().position(|&id| id == shortcut.id()) {
            names[i] = shortcut.trigger_description().trim().to_owned();
        }
    }
    let keys = names.each_ref().map(|s| !s.is_empty());
    if let Ok(mut live) = labels.lock() {
        *live = names;
    }
    let _ = tx.unbounded_send(Signal::PortalKeys(keys));
}

pub(super) async fn listen(
    prefs: Preferences,
    tx: Events,
    labels: Labels,
    mut configure: mpsc::Receiver<()>,
) {
    loop {
        let _ = session(prefs, &tx, &labels, &mut configure).await;
        publish(&[], &labels, &tx);
        // Denial, loss of a session or a missing portal must not cause repeated prompts.
        if configure.recv().await.is_none() {
            return;
        }
    }
}

async fn session(
    prefs: Preferences,
    tx: &Events,
    labels: &Labels,
    configure: &mut mpsc::Receiver<()>,
) -> Result<(), Error> {
    let portal = GlobalShortcuts::new().await?;
    let session = portal.create_session(Default::default()).await?;
    let mut activated = portal.receive_activated().await?;
    let mut changed = portal.receive_shortcuts_changed().await?;
    let mut closed = session.receive_closed().await?;
    let path = serde_json::to_value(&session)
        .ok()
        .and_then(|s| s.as_str().map(str::to_owned))
        .ok_or(Error::NoResponse)?;
    let lang = prefs.locale.language();
    let shortcuts = [prefs.capture, prefs.recent]
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let trigger =
                key.label().replace("Ctrl+", "CTRL+").replace("Shift+", "SHIFT+").replace("Alt+", "ALT+");
            NewShortcut::new(IDS[i], [lang.capture(), lang.recent()][i]).preferred_trigger(trigger.as_str())
        })
        .collect::<Vec<_>>();
    let answer = portal.bind_shortcuts(&session, &shortcuts, None, Default::default()).await?.response()?;
    publish(answer.shortcuts(), labels, tx);
    loop {
        tokio::select! {
            event = activated.next() => {
                let Some(event) = event else { break; };
                if event.session_handle().as_str() != path { continue; }
                if let Some(i) = IDS.iter().position(|&s| s == event.shortcut_id()) {
                    let _ = tx.unbounded_send(Signal::Hotkey([Action::Capture, Action::Recent][i]));
                }
            }
            event = changed.next() => {
                let Some(event) = event else { break; };
                if event.session_handle().as_str() == path { publish(event.shortcuts(), labels, tx); }
            }
            _ = closed.next() => return Ok(()),
            request = configure.recv() => {
                if request.is_none() { break; }
                if portal.version() >= 2 {
                    let _ = portal.configure_shortcuts(&session, None, Default::default()).await;
                }
            }
        }
    }
    session.close().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_accept_explicit_area_and_local_file() {
        assert!(!area_supported(2, AvailableTargets::AREA));
        assert!(!area_supported(3, AvailableTargets::SCREEN | AvailableTargets::WINDOW));
        assert!(area_supported(3, AvailableTargets::AREA));
        for uri in [
            "file:relative",
            "https://example.org/a.png",
            "file://host/tmp/a",
            "file:///tmp/a?b",
            "file:////host/a",
            "file:///tmp/a#b",
            "file:///tmp/a%00b",
        ] {
            assert!(local_path(uri).is_err());
        }
        assert_eq!(local_path("file:///tmp/a%20b.png").unwrap(), PathBuf::from("/tmp/a b.png"));
        assert_eq!(fault(Error::Response(ResponseError::Cancelled)), Code::Cancelled);
        assert_eq!(fault(Error::Portal(PortalError::NotAllowed(String::new()))), Code::PermissionDenied);
    }
}
