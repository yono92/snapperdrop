//! 트레이 메뉴는 카드와 수명이 다른 임시 창이다.
use super::{card, Action, Control, Message, Page, Phase, Trial};
use iced::{keyboard::key::Named, window, Size, Task};

pub(super) const SIZE: Size = Size::new(276., 224.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Capture,
    Recent,
    Settings,
    Quit,
}

const ITEMS: [Item; 4] = [Item::Capture, Item::Recent, Item::Settings, Item::Quit];

enum State {
    Open(Option<Item>),
    Closing(Option<Item>),
}

pub(super) struct Popup {
    pub id: window::Id,
    state: State,
}

impl Popup {
    pub fn selected(&self) -> Option<Item> {
        match self.state {
            State::Open(selected) => selected,
            State::Closing(_) => None,
        }
    }

    pub fn dismiss(&mut self, intent: Option<Item>) -> Task<Message> {
        if matches!(self.state, State::Closing(_)) {
            return Task::none();
        }
        self.state = State::Closing(intent);
        window::close(self.id)
    }

    pub fn mouse_moved(&mut self) {
        if let State::Open(selected) = &mut self.state {
            *selected = None;
        }
    }

    pub fn key(&mut self, key: Named) -> Task<Message> {
        let State::Open(selected) = self.state else { return Task::none() };
        let index = ITEMS.iter().position(|item| Some(*item) == selected);
        let len = ITEMS.len();
        let next = match key {
            Named::Escape => return self.dismiss(None),
            Named::Enter if selected.is_some() => return self.dismiss(selected),
            Named::ArrowDown => index.map_or(0, |i| (i + 1) % len),
            Named::ArrowUp => index.map_or(len - 1, |i| (i + len - 1) % len),
            Named::Home => 0,
            Named::End => len - 1,
            _ => return Task::none(),
        };
        self.state = State::Open(Some(ITEMS[next]));
        Task::none()
    }
}

fn settings() -> window::Settings {
    let mut config = card::settings(0);
    config.size = SIZE;
    config.visible = false;
    config.position = window::Position::Default;
    #[cfg(windows)]
    {
        config.platform_specific.skip_taskbar = true;
    }
    config
}

impl Trial {
    pub(super) fn toggle_tray(&mut self, x: i32, y: i32) -> Task<Message> {
        if let Some(menu) = &mut self.popup {
            return menu.dismiss(None);
        }
        if !self.tray
            || self.fixtures
            || !matches!(self.card.phase, Phase::Ready | Phase::Dormant)
            || self.card.active.is_some()
            || self.work.is_some()
            || self.book.idle().is_err()
        {
            return Task::none();
        }
        self.card.gesture = None;
        self.menu_open = false;
        let (id, open) = window::open(settings());
        self.popup = Some(Popup { id, state: State::Open(None) });
        open.then(move |id| {
            #[cfg(windows)]
            let placed = window::run(id, move |window| super::native::show_tray_menu(window, x, y, SIZE));
            #[cfg(not(windows))]
            let placed = {
                let _ = (x, y);
                Task::done(false)
            };
            placed.then(move |ok| {
                if ok {
                    Task::none()
                } else {
                    window::set_mode(id, window::Mode::Windowed).chain(window::gain_focus(id))
                }
            })
        })
    }

    pub(super) fn tray_closed(&mut self) -> Task<Message> {
        let Some(menu) = self.popup.take() else { return Task::none() };
        self.last_input = std::time::Instant::now();
        let State::Closing(Some(intent)) = menu.state else { return Task::none() };
        if self.work.is_some() || self.card.active.is_some() || self.book.idle().is_err() {
            return Task::none();
        }
        match intent {
            Item::Capture => self.invoke(Action::Capture),
            Item::Recent => self.invoke(Action::Recent),
            Item::Settings => self.show(Page::Settings).chain(window::gain_focus(self.card.key.id)),
            Item::Quit => self.control(Control::Quit),
        }
    }
}
