//! Register AppKit objects and begin drags on the Iced window thread.
mod keys;
mod recording;
pub(crate) use recording::video;
use super::{
    unix::{self, Events},
    CaptureTarget, Signal,
};
use crate::{
    app::core::Delivery as Transfer,
    domain::{Code, Outcome},
    i18n::Language,
    preferences::Preferences,
};
use iced::{futures::channel::oneshot, window, Task};
pub(crate) use keys::Bindings;
use std::{
    cell::RefCell,
    process::{Command, Stdio},
    sync::Mutex,
};
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem},
    Icon, TrayIcon, TrayIconBuilder,
};

#[derive(PartialEq)]
struct Display {
    id: u32,
    points: [f64; 4],
    pixels: (u64, u64),
    rotation: f64,
}

fn layout() -> Result<Vec<Display>, Code> {
    use core_graphics::display::CGDisplay;
    let mut ids = CGDisplay::active_displays().map_err(|_| Code::DisplayChanged)?;
    if ids.is_empty() {
        return Err(Code::DisplayChanged);
    }
    ids.sort_unstable();
    ids.into_iter()
        .map(|id| {
            let display = CGDisplay::new(id);
            let rect = display.bounds();
            let mode = display.display_mode().ok_or(Code::DisplayChanged)?;
            Ok(Display {
                id,
                points: [rect.origin.x, rect.origin.y, rect.size.width, rect.size.height],
                pixels: (mode.pixel_width(), mode.pixel_height()),
                rotation: display.rotation(),
            })
        })
        .collect()
}

fn capture_flags(target: CaptureTarget) -> &'static [&'static str] {
    match target {
        CaptureTarget::Area => &["-i", "-s"],
        CaptureTarget::Window => &["-i", "-w", "-o"],
        CaptureTarget::Screen => &["-m"],
    }
}

#[test]
fn system_picker_never_upgrades_a_selection_to_full_screen() {
    assert_eq!(capture_flags(CaptureTarget::Area), ["-i", "-s"]);
    assert_eq!(capture_flags(CaptureTarget::Window), ["-i", "-w", "-o"]);
    assert_eq!(capture_flags(CaptureTarget::Screen), ["-m"]);
}

pub(crate) fn select(_: Language, target: CaptureTarget) -> Result<image::RgbaImage, Code> {
    let access = core_graphics::access::ScreenCaptureAccess;
    if !access.preflight() && !access.request() {
        return Err(Code::PermissionDenied);
    }
    let before = layout()?;
    // Let the system picker handle Retina scaling and displays with negative origins.
    // Never use -c (clipboard), the user's screenshots folder, or a noninteractive fallback.
    let dir = tempfile::tempdir_in(unix::base()?).map_err(|_| Code::StorageFailed)?;
    let output = dir.path().join("selection.png");
    let status = Command::new("/usr/sbin/screencapture")
        .args(capture_flags(target))
        .args(["-x", "-t", "png"])
        .arg(&output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| Code::AreaUnavailable)?;
    if !output.try_exists().map_err(|_| Code::CaptureFailed)? {
        return Err(if target == CaptureTarget::Screen { Code::CaptureFailed } else { Code::Cancelled });
    }
    if !status.success() {
        return Err(Code::CaptureFailed);
    }
    if layout()? != before {
        return Err(Code::DisplayChanged);
    }
    unix::read_png(&output)
}

thread_local! {
    static MENU: RefCell<Option<(TrayIcon, Vec<MenuItem>)>> = const { RefCell::new(None) };
}

pub(crate) struct Service(Events);

impl Service {
    pub(crate) fn new(_: Preferences, events: Events) -> Result<Self, Code> {
        Ok(Self(events))
    }
    pub(crate) fn system_shortcuts(&self) -> bool {
        false
    }

    pub(crate) fn attach(&self, id: window::Id, lang: Language) -> Task<window::Id> {
        let events = self.0.clone();
        window::run(id, move |_| {
            MENU.with_borrow_mut(|slot| {
                if let Some((_, items)) = slot {
                    for (item, (name, _)) in items.iter().zip(unix::menu(lang)) {
                        item.set_text(name);
                    }
                } else if let Some(tray) = create_menu(lang, events.clone()) {
                    *slot = Some(tray);
                    let _ = events.unbounded_send(Signal::TrayReady);
                }
            });
            id
        })
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        MENU.with_borrow_mut(|slot| *slot = None);
    }
}

fn create_menu(lang: Language, events: Events) -> Option<(TrayIcon, Vec<MenuItem>)> {
    let menu = Menu::new();
    let mut items = Vec::new();
    let mut actions = Vec::new();
    for (label, action) in unix::menu(lang) {
        let item = MenuItem::new(label, true, None);
        menu.append(&item).ok()?;
        actions.push((item.id().clone(), action));
        items.push(item);
    }
    let rgba = image::load_from_memory(include_bytes!("../../../icons/128x128.png")).ok()?.into_rgba8();
    let icon = Icon::from_rgba(rgba.into_raw(), 128, 128).ok()?;
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_tooltip("SnapperDrop")
        .build()
        .ok()?;
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        if let Some((_, signal)) = actions.iter().find(|(id, _)| *id == event.id) {
            let _ = events.unbounded_send(*signal);
        }
    })));
    Some((tray, items))
}

pub(super) fn start(id: window::Id, transfer: Transfer) -> Task<Outcome> {
    use drag::{DragItem, DragMode, DragResult, Image, Options};
    window::run(id, move |window| {
        let (tx, rx) = oneshot::channel();
        let Ok((paths, preview)) = transfer.delivery() else { return Err(Outcome::Failed) };
        if objc2_app_kit::NSEvent::pressedMouseButtons() & 1 == 0 {
            return Err(Outcome::Cancelled);
        }
        let complete = Mutex::new(Some(tx));
        drag::start_drag(
            &window,
            DragItem::Files(paths),
            Image::Raw(preview),
            move |result, _| {
                if let Ok(mut slot) = complete.lock() {
                    if let Some(tx) = slot.take() {
                        let _ = tx.send(match result {
                            DragResult::Dropped => Outcome::Dropped,
                            DragResult::Cancel => Outcome::Cancelled,
                        });
                    }
                }
            },
            Options { mode: DragMode::Copy, ..Default::default() },
        )
        .map_err(|_| Outcome::Failed)?;
        Ok(rx)
    })
    .then(|pending| match pending {
        Ok(rx) => Task::perform(rx, |result| result.unwrap_or(Outcome::Failed)),
        Err(outcome) => Task::done(outcome),
    })
}
