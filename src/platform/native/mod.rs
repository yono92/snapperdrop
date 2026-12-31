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

use crate::domain::launch::Action;

#[derive(Debug, Clone, Copy)]
pub enum Signal {
    Invoke(Action),
    Hotkey(Action),
    #[cfg(windows)]
    PrintScreen(i32),
    #[cfg(windows)]
    PrintResult(desktop::PrintResult),
    TrayReady,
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

use crate::{app::core::Transfer, domain::Outcome};
use iced::{window, Task};

pub fn start(id: window::Id, transfer: Transfer) -> Task<Outcome> {
    #[cfg(windows)]
    {
        window::run(id, move |window| windows::start(window, transfer))
    }
    #[cfg(not(windows))]
    {
        // 다른 플랫폼은 T009~T011까지 OS 송신을 허용하지 않는다.
        let _ = (id, transfer);
        Task::done(Outcome::Failed)
    }
}
