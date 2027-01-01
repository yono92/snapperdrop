//! 트레이 메뉴는 카드와 수명이 다른 임시 창이다.
use super::{card, Action, Control, Message, Page, Phase, Trial};
use iced::{keyboard::key::Named, window, Size, Task};

pub(super) const SIZE: Size = Size::new(276., 264.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Item {
    Capture,
    Recent,
    Settings,
    Video,
    Quit,
}

const ITEMS: [Item; 5] = [Item::Capture, Item::Recent, Item::Settings, Item::Video, Item::Quit];

enum State {
    Opening,
    Open(Option<Item>),
    Closing(Option<Item>),
}

pub(super) struct Popup {
    pub id: window::Id,
    state: State,
}

impl Popup {
    #[cfg(windows)]
    pub(super) fn closing(&self) -> bool {
        matches!(self.state, State::Closing(_))
    }
    pub fn selected(&self) -> Option<Item> {
        match self.state {
            State::Open(selected) => selected,
            State::Opening | State::Closing(_) => None,
        }
    }

    pub fn ready(&mut self) -> Task<Message> {
        match self.state {
            State::Opening => {
                self.state = State::Open(None);
                // winit의 표시 상태와 실제 창을 일치시켜 포커스 상실과 Esc를 받는다.
                window::set_mode(self.id, window::Mode::Windowed).chain(window::gain_focus(self.id))
            }
            // 생성 중에 단축키를 눌렀다면 숨겨진 창을 표시하지 않고 바로 닫는다.
            State::Closing(_) => window::close(self.id),
            State::Open(_) => Task::none(),
        }
    }

    pub fn dismiss(&mut self, intent: Option<Item>) -> Task<Message> {
        let task = match self.state {
            State::Closing(_) => return Task::none(),
            State::Opening => Task::none(),
            State::Open(_) => window::close(self.id),
        };
        self.state = State::Closing(intent);
        task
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
        if !self.tray || self.fixtures || self.card.active.is_some() {
            return Task::none();
        }
        // 선택 창을 닫은 후 픽셀 읽기·저장·카드 생성 중에 들어온 요청을 한 번만 실행한다.
        // 촬영이 끝나기 전에 메뉴가 사진에 들어가지 않도록 새 카드의 Ready까지 기다린다.
        if matches!(self.card.phase, Phase::Opening | Phase::Closing)
            || (self.card.phase == Phase::Dormant
                && matches!(self.work, Some((_, super::work::Kind::Capture))))
        {
            // A repeated Recent launch during card creation must not consume
            // the subsequent tray click. An explicit new capture still wins.
            if self.deferred == Some(Action::Recent) {
                self.deferred = None;
            }
            self.pending_tray = Some((x, y));
            return Task::none();
        }
        if !matches!(self.card.phase, Phase::Ready | Phase::Dormant)
            || self.work.is_some()
            || self.book.idle().is_err()
        {
            return Task::none();
        }
        self.card.gesture = None;
        self.menu_open = false;
        let (id, open) = window::open(settings());
        self.popup = Some(Popup { id, state: State::Opening });
        open.then(move |id| {
            #[cfg(windows)]
            let placed = window::run(id, move |window| super::native::position_tray_menu(window, x, y, SIZE));
            #[cfg(not(windows))]
            let placed = {
                let _ = (x, y);
                Task::done(())
            };
            placed.map(move |()| Message::Ready(id))
        })
    }

    pub(super) fn tray_closed(&mut self) -> Task<Message> {
        let Some(menu) = self.popup.take() else { return Task::none() };
        self.last_input = std::time::Instant::now();
        if self.work.is_some() || self.card.active.is_some() || self.book.idle().is_err() {
            return Task::none();
        }
        let intent = match menu.state {
            State::Closing(Some(intent)) => intent,
            _ if !self.reachable() => Item::Settings,
            _ => return Task::none(),
        };
        match intent {
            Item::Capture => self.invoke(Action::Capture),
            Item::Recent => self.invoke(Action::Recent),
            Item::Settings => self.show(Page::Settings).chain(window::gain_focus(self.card.key.id)),
            Item::Video=>self.video_key(false),
            Item::Quit => self.control(Control::Quit),
        }
    }
}
