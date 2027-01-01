//! X11 and Wayland must never silently capture through each other's backend.
mod keys;
mod portal;
pub(crate) use keys::Bindings;
pub(crate) use selection::video;
mod selection;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod recording_tests;
pub(crate) mod wayland;
mod xdnd;

use super::{
    unix::{self, Events},
    Action, CaptureTarget, Signal,
};
use crate::{
    app::core::Delivery as Transfer,
    domain::{Code, Outcome},
    i18n::Language,
    preferences::Preferences,
};
use iced::{futures::channel::oneshot, window, Task};
use ksni::TrayMethods;
use std::{
    io::Write,
    os::unix::ffi::OsStrExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{Arc, Mutex},
};
use tokio::sync::{mpsc, watch};

pub(crate) fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
        || std::env::var_os("WAYLAND_SOCKET").is_some_and(|v| !v.is_empty())
        || std::env::var_os("XDG_SESSION_TYPE").as_deref() == Some("wayland".as_ref())
}

pub(crate) fn record(output: crate::storage::series::Output) -> Result<Option<image::RgbaImage>, Code> {
    if wayland() { return Err(Code::AreaUnavailable); }
    selection::record(output)
}

pub(crate) fn attach_card(id: window::Id) -> Task<window::Id> {
    if wayland() {
        window::run(id, move |window| {
            wayland::attach(window);
            id
        })
    } else {
        Task::done(id)
    }
}

pub(crate) fn cancel_drag() {
    if !wayland() {
        xdnd::cancel();
    }
}

pub(crate) fn select(_: Language, target: CaptureTarget) -> Result<image::RgbaImage, Code> {
    if wayland() {
        portal::capture(target)
    } else {
        selection::capture(target)
    }
}

pub(super) fn copy_image(image: image::RgbaImage) -> Result<(), Code> {
    // wl-copy forks the selection owner and continues serving image/png after the card closes.
    // No temporary file or shell. Never read back the clipboard.
    let mut pipe = Command::new("wl-copy")
        .args(["--type", "image/png"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| Code::ClipboardFailed)?;
    let result = pipe.stdin.take().is_some_and(|stdin| {
        use image::ImageEncoder;
        let mut buffer = std::io::BufWriter::new(stdin);
        image::codecs::png::PngEncoder::new(&mut buffer)
            .write_image(&image, image.width(), image.height(), image::ExtendedColorType::Rgba8)
            .is_ok()
            && buffer.flush().is_ok()
    });
    if pipe.wait().is_ok_and(|s| s.success()) && result {
        Ok(())
    } else {
        Err(Code::ClipboardFailed)
    }
}

type Labels = Arc<Mutex<[String; 4]>>;

pub(crate) struct Service {
    lang: watch::Sender<Language>,
    configure: mpsc::Sender<()>,
    labels: Labels,
    system: bool,
}

impl Service {
    pub(crate) fn new(prefs: Preferences, events: Events) -> Result<Self, Code> {
        let system = wayland();
        let (lang, mut changes) = watch::channel(prefs.locale.language());
        let (configure, requests) = mpsc::channel(1);
        let labels = Labels::default();
        let triggers = labels.clone();
        std::thread::Builder::new()
            .name("snapper-portals".into())
            .spawn(move || {
                let Ok(runtime) = runtime() else { return };
                runtime.block_on(async {
                    if system {
                        tokio::spawn(portal::listen(prefs, events.clone(), triggers, requests));
                    }
                    let icon = Tray { events: events.clone(), lang: prefs.locale.language() };
                    let handle = icon.spawn().await.ok();
                    if handle.is_some() {
                        let _ = events.unbounded_send(Signal::TrayReady);
                    }
                    while changes.changed().await.is_ok() {
                        let lang = *changes.borrow_and_update();
                        if let Some(tray) = &handle {
                            tray.update(move |t| t.lang = lang).await;
                        }
                    }
                    if let Some(tray) = handle {
                        tray.shutdown().await;
                    }
                });
            })
            .map_err(|_| Code::WindowFailed)?;
        Ok(Self { lang, configure, labels, system })
    }

    pub(crate) fn system_shortcuts(&self) -> bool {
        self.system
    }
    pub(crate) fn configure(&self) {
        let _ = self.configure.try_send(());
    }
    pub(crate) fn label(&self, i: usize) -> Option<String> {
        self.labels.lock().ok()?.get(i).filter(|s| !s.is_empty()).cloned()
    }
    pub(crate) fn attach(&self, id: window::Id, lang: Language) -> Task<window::Id> {
        let _ = self.lang.send_if_modified(|old| {
            let changed = *old != lang;
            *old = lang;
            changed
        });
        attach_card(id)
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, Code> {
    tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|_| Code::AreaUnavailable)
}

struct Tray {
    events: Events,
    lang: Language,
}
impl ksni::Tray for Tray {
    fn id(&self) -> String {
        "snapperdrop".into()
    }
    fn title(&self) -> String {
        "SnapperDrop".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        let Ok(icon) = image::load_from_memory(include_bytes!("../../../icons/128x128.png")) else {
            return vec![];
        };
        let mut data = icon.into_rgba8().into_raw();
        for pixel in data.chunks_exact_mut(4) {
            pixel.rotate_right(1);
        }
        vec![ksni::Icon { width: 128, height: 128, data }]
    }
    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        let _ = self.events.unbounded_send(Signal::Invoke(Action::Recent));
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        unix::menu(self.lang)
            .into_iter()
            .map(|(label, signal)| {
                ksni::menu::StandardItem {
                    label: label.into(),
                    activate: Box::new(move |this: &mut Self, _| {
                        let _ = this.events.unbounded_send(signal);
                    }),
                    ..Default::default()
                }
                .into()
            })
            .collect()
    }
    fn tray_available(&self) {
        let _ = self.events.unbounded_send(Signal::TrayReady);
    }
    fn tray_unavailable(&self, _: ksni::Error) -> bool {
        let _ = self.events.unbounded_send(Signal::TrayUnavailable);
        true
    }
}

fn uri_list(paths: &[PathBuf]) -> Vec<u8> {
    let mut result = Vec::new();
    for path in paths {
        result.extend_from_slice(b"file://");
        for &b in path.as_os_str().as_bytes() {
            if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
                result.push(b);
            } else {
                let _ = write!(result, "%{b:02X}");
            }
        }
        result.extend_from_slice(b"\r\n");
    }
    result
}

pub(super) fn start(id: window::Id, transfer: Transfer) -> Task<Outcome> {
    let (tx, rx) = oneshot::channel();
    if wayland() {
        return window::run(id, move |window| {
            wayland::begin(window, transfer, tx);
            rx
        })
        .then(|rx| Task::perform(rx, |r| r.unwrap_or(Outcome::Failed)));
    }
    xdnd::arm();
    let _ = std::thread::Builder::new().name("snapper-xdnd".into()).spawn(move || {
        let outcome = match transfer.delivery() {
            Ok((paths, _)) => xdnd::send(&uri_list(&paths)).unwrap_or(Outcome::Failed),
            Err(_) => Outcome::Failed,
        };
        let _ = tx.send(outcome);
    });
    Task::perform(rx, |r| r.unwrap_or(Outcome::Failed))
}

#[test]
fn builds_an_ordered_uri_list_with_no_unescaped_separators() {
    let list = uri_list(&["/tmp/팀 #1%.png".into(), "/a\nb.png".into()]);
    assert_eq!(list, b"file:///tmp/%ED%8C%80%20%231%25.png\r\nfile:///a%0Ab.png\r\n");
}
