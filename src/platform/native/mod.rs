#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub(crate) mod desktop;
#[cfg(windows)]
pub(crate) mod integration;
#[cfg(windows)]
pub(crate) mod selection;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub(crate) use unix::desktop;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(crate) use linux::{attach_card, cancel_drag, wayland};
#[cfg(target_os = "macos")]
mod macos;

#[cfg(unix)]
pub(crate) use host::select;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureTarget {
    Area,
    Window,
    Screen,
    #[cfg(target_os = "linux")]
    DesktopPicker,
}
#[cfg(windows)]
pub(crate) use integration::launch_request;
#[cfg(target_os = "linux")]
use linux as host;
#[cfg(target_os = "macos")]
use macos as host;
#[cfg(windows)]
pub(crate) use selection::select;
#[cfg(windows)]
pub(crate) use selection::{record,video};
#[cfg(unix)]
pub(crate) use host::video;
#[cfg(target_os = "linux")]
pub(crate) use linux::record;

#[cfg(unix)]
pub(crate) fn launch_request() -> Option<crate::domain::launch::Launch> {
    use crate::domain::launch;
    launch::parse(std::env::args_os().skip(1)).map(launch::Launch::User)
}

#[cfg(windows)]
pub(crate) const FONT: iced::Font = iced::Font::with_name("Malgun Gothic");
#[cfg(target_os = "macos")]
pub(crate) const FONT: iced::Font = iced::Font::with_name("Apple SD Gothic Neo");
#[cfg(target_os = "linux")]
pub(crate) const FONT: iced::Font = iced::Font::DEFAULT;

use crate::domain::{launch::Action, Code};

pub(crate) fn base() -> Result<std::path::PathBuf, Code> {
    #[cfg(windows)]
    return Ok(std::env::temp_dir().join("SnapperDrop-006"));
    #[cfg(unix)]
    unix::base()
}

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    Invoke(Action),
    Hotkey(Action),
    Video(bool),
    #[cfg(windows)]
    PrintScreen(i32),
    #[cfg(windows)]
    PrintResult(desktop::PrintResult),
    #[cfg(unix)]
    Settings,
    #[cfg(unix)]
    Quit,
    #[cfg(target_os = "linux")]
    TrayUnavailable,
    #[cfg(target_os = "linux")]
    PortalKeys([bool; 4]),
    TrayReady,
    #[cfg(any(windows, test))]
    Tray {
        x: i32,
        y: i32,
    },
    Rebound(bool),
    Disconnected,
}

#[cfg(windows)]
pub(crate) use tray::{position_card, position_tray_menu};
#[cfg(windows)]
pub(crate) use windows::primary_work_size;

use crate::{app::core::Delivery as Transfer, domain::Outcome};

#[cfg(unix)]
impl Signal {
    fn shortcut(index:usize)->Self{
        [Self::Hotkey(Action::Capture),Self::Hotkey(Action::Recent),Self::Video(false),Self::Video(true)][index]
    }
}
use iced::{window, Task};

pub fn start(id: window::Id, transfer: Transfer) -> Task<Outcome> {
    #[cfg(windows)]
    {
        window::run(id, move |window| windows::start(window, transfer))
    }
    #[cfg(unix)]
    host::start(id, transfer)
}

pub(crate) fn copy_image(files: &crate::storage::Store, index: usize) -> Result<(), Code> {
    let image = files.original(index)?;
    #[cfg(target_os = "linux")]
    if linux::wayland() {
        return linux::copy_image(image);
    }
    let (width, height) = image.dimensions();
    let data =
        arboard::ImageData { width: width as usize, height: height as usize, bytes: image.into_raw().into() };
    #[cfg(target_os = "linux")]
    {
        // X11 serves requests after the copy operation returns.
        static OWNER: std::sync::Mutex<Option<arboard::Clipboard>> = std::sync::Mutex::new(None);
        let mut owner = OWNER.lock().map_err(|_| Code::ClipboardFailed)?;
        if owner.is_none() {
            *owner = Some(arboard::Clipboard::new().map_err(|_| Code::ClipboardFailed)?);
        }
        owner.as_mut().unwrap().set_image(data).map_err(|_| Code::ClipboardFailed)
    }
    #[cfg(not(target_os = "linux"))]
    arboard::Clipboard::new().and_then(|mut target| target.set_image(data)).map_err(|_| Code::ClipboardFailed)
}
