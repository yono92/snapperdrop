mod recording;
use super::{CaptureTarget, Code, Events, Labels, Preferences, Signal};
use ashpd::{
    desktop::{
        global_shortcuts::{GlobalShortcuts, NewShortcut, Shortcut},
        screenshot::{AvailableTargets, ScreenshotOptions, ScreenshotProxy},
        ResponseError,
    },
    Error, PortalError,
};
use iced::futures::StreamExt;
pub(crate) use recording::video;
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

fn explicit_target(
    version: u32,
    supported: AvailableTargets,
    target: CaptureTarget,
) -> Result<AvailableTargets, Code> {
    let requested = match target {
        CaptureTarget::Area => AvailableTargets::AREA,
        CaptureTarget::Window => AvailableTargets::WINDOW,
        CaptureTarget::Screen => AvailableTargets::SCREEN,
        CaptureTarget::DesktopPicker => return Err(Code::InvalidSelection),
    };
    (version >= 3 && supported.contains(requested))
        .then_some(requested)
        .ok_or(Code::AreaUnavailable)
}

async fn request(target: CaptureTarget) -> Result<PathBuf, Code> {
    // Don't leave a cached portal connection tied to this short-lived worker runtime.
    let bus = ashpd::zbus::Connection::session()
        .await
        .map_err(|_| Code::AreaUnavailable)?;
    let proxy = ScreenshotProxy::with_connection(bus).await.map_err(|e| match e {
        Error::Zbus(_) => Code::AreaUnavailable,
        _ => fault(e),
    })?;
    // v2 only offers an interactive hint, with no way to force a specific target.
    // Never silently broaden an area or window request to this separate option.
    let options = if target == CaptureTarget::DesktopPicker && proxy.version() >= 2 {
        ScreenshotOptions::default().set_interactive(true)
    } else {
        if proxy.version() < 3 {
            return Err(Code::AreaUnavailable);
        }
        let requested = explicit_target(
            proxy.version(),
            proxy.available_targets().await.map_err(fault)?,
            target,
        )?;
        ScreenshotOptions::default().set_target(requested)
    };
    let response = proxy
        .screenshot(None, options)
        .await
        .map_err(fault)?
        .response()
        .map_err(fault)?;
    local_path(response.uri().as_str())
}

pub(super) fn capture(target: CaptureTarget) -> Result<image::RgbaImage, Code> {
    let path = super::runtime()?.block_on(request(target))?;
    super::unix::read_png(&path)
}

const IDS: [&str; 4] = ["capture", "recent", "record-video", "pause-video"];

fn publish(shortcuts: &[Shortcut], labels: &Labels, tx: &Events) {
    let mut names: [String; 4] = Default::default();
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
    let shortcuts = prefs
        .global()
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let trigger = key
                .label()
                .replace("Ctrl+", "CTRL+")
                .replace("Shift+", "SHIFT+")
                .replace("Alt+", "ALT+");
            let shortcut = NewShortcut::new(
                IDS[i],
                [
                    lang.capture(),
                    lang.recent(),
                    lang.video_key(),
                    lang.video_pause_key(),
                ][i],
            );
            if i < 2 {
                shortcut.preferred_trigger(trigger.as_str())
            } else {
                shortcut
            }
        })
        .collect::<Vec<_>>();
    let answer = portal
        .bind_shortcuts(&session, &shortcuts, None, Default::default())
        .await?
        .response()?;
    publish(answer.shortcuts(), labels, tx);
    loop {
        tokio::select! {
            event = activated.next() => {
                let Some(event) = event else { break; };
                if event.session_handle().as_str() != path { continue; }
                if let Some(i) = IDS.iter().position(|&s| s == event.shortcut_id()) {
                    let _ = tx.unbounded_send(Signal::shortcut(i));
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
    fn never_request_a_different_or_implicit_target() {
        let all = AvailableTargets::AREA | AvailableTargets::WINDOW | AvailableTargets::SCREEN;
        for (choice, flag) in [
            (CaptureTarget::Area, AvailableTargets::AREA),
            (CaptureTarget::Window, AvailableTargets::WINDOW),
            (CaptureTarget::Screen, AvailableTargets::SCREEN),
        ] {
            assert!(explicit_target(2, all, choice).is_err());
            assert!(explicit_target(3, all & !flag, choice).is_err());
            assert_eq!(explicit_target(3, all, choice).unwrap(), flag);
        }
    }

    #[test]
    fn only_accept_local_file() {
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
        assert_eq!(
            local_path("file:///tmp/a%20b.png").unwrap(),
            PathBuf::from("/tmp/a b.png")
        );
        assert_eq!(fault(Error::Response(ResponseError::Cancelled)), Code::Cancelled);
        assert_eq!(
            fault(Error::Portal(PortalError::NotAllowed(String::new()))),
            Code::PermissionDenied
        );
    }
}
