use super::{keyboard, native, tray, window, Control, Message, Page, Phase, Preferences, Task, Trial};
use native::{
    desktop::PrintResult,
    integration::{self, Login, Settings},
};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    Open,
    Print(bool),
    Retry,
    Login(bool),
    Refresh,
    Tray(bool),
    Settings(Settings),
    Back,
}

#[derive(Clone, Copy)]
pub(super) enum Event {
    Focus(window::Id),
    Login(u64, Login),
    Opened(Settings, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PrintStatus {
    Normal,
    Conflict,
    ReleaseFailed,
    SaveFailed,
    Unavailable,
}

#[derive(Clone, Copy)]
struct Pending {
    ticket: u64,
    enabled: bool,
    before: bool,
    rollback: bool,
}

pub(super) struct Integration {
    pub active: Option<i32>,
    pub status: PrintStatus,
    pending: Option<Pending>,
    sequence: u64,
    pub login: Login,
    reading: Option<(u64, Option<bool>)>,
    pub change_failed: bool,
    pub tray_save_failed: bool,
    pub fallback: Option<Settings>,
    pub focus: Option<Intent>,
    pub recover_at: Option<Instant>,
}

impl Integration {
    pub fn new(prefs: Preferences, active: Option<i32>) -> Self {
        Self {
            active,
            status: if prefs.print_screen_enabled && active.is_none() {
                PrintStatus::Conflict
            } else {
                PrintStatus::Normal
            },
            pending: None,
            sequence: 0,
            login: Login::Unknown,
            reading: None,
            change_failed: false,
            tray_save_failed: false,
            fallback: None,
            focus: None,
            recover_at: None,
        }
    }
    pub fn disconnect(&mut self) {
        self.active = None;
        self.pending = None;
        self.status = PrintStatus::Unavailable;
        self.recover_at = None;
    }
    pub fn reading(&self) -> bool {
        self.reading.is_some()
    }
    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }
    pub fn offered(&self, prefs: Preferences) -> bool {
        self.active.is_some() || prefs.print_screen_enabled || self.status == PrintStatus::Conflict
    }
    #[cfg(test)]
    pub(super) fn simulate_request(&mut self, enabled: bool, rollback: bool) -> u64 {
        self.pending(enabled, rollback).ticket
    }
    fn pending(&mut self, enabled: bool, rollback: bool) -> Pending {
        self.sequence += 1;
        let p = Pending { ticket: self.sequence, enabled, before: self.active.is_some(), rollback };
        self.pending = Some(p);
        p
    }
}

fn worker<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    done: impl Fn(Option<T>) -> Event + Send + 'static,
) -> Task<Message> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    let _ = std::thread::Builder::new().name("windows-settings".into()).spawn(move || {
        let _ = tx.send(job());
    });
    Task::perform(async move { rx.await.ok() }, move |value| Message::Windows(done(value)))
}

impl Trial {
    pub(super) fn print_pressed(&mut self, id: i32) -> Task<Message> {
        if self.windows.active != Some(id)
            || self.windows.busy()
            || self.fixtures
            || self.recording.is_some()
            || self.binding.is_some()
            || self.work.is_some()
            || self.card.active.is_some()
            || self.card.gesture.is_some()
            || self.book.idle().is_err()
            || !matches!(self.card.phase, Phase::Dormant | Phase::Ready)
            || (self.card.phase == Phase::Ready
                && !matches!(self.page, Page::Main | Page::Folded | Page::History))
        {
            return Task::none();
        }
        if let Some(menu) = &mut self.popup {
            if !menu.closing() {
                return menu.dismiss(Some(tray::Item::Capture));
            }
            return Task::none();
        }
        self.capture(false)
    }

    fn request_print(&mut self, enable: bool, rollback: bool) {
        if self.windows.busy() {
            return;
        }
        let p = self.windows.pending(enable, rollback);
        if !enable && !p.before {
            self.finish_print(PrintResult { ticket: p.ticket, enable, active: None, release_failed: false });
        } else if !self.desktop.as_ref().is_some_and(|d| d.set_print(p.ticket, enable)) {
            self.windows.pending = None;
            self.windows.status = if rollback { PrintStatus::SaveFailed } else { PrintStatus::Unavailable };
        }
    }

    pub(super) fn finish_print(&mut self, result: PrintResult) {
        let Some(p) = self.windows.pending else {
            return;
        };
        if result.ticket != p.ticket || result.enable != p.enabled {
            return;
        }
        self.windows.pending = None;
        self.windows.active = result.active;
        self.windows.focus = None;
        self.windows.status = if p.rollback {
            PrintStatus::SaveFailed
        } else if result.release_failed {
            PrintStatus::ReleaseFailed
        } else if p.enabled != result.active.is_some() {
            PrintStatus::Conflict
        } else {
            let next = Preferences { print_screen_enabled: p.enabled, ..self.prefs };
            if next.print_screen_enabled == self.prefs.print_screen_enabled
                || next.save(self.settings_file.as_deref()).is_ok()
            {
                self.prefs = next;
                PrintStatus::Normal
            } else {
                self.windows.status = PrintStatus::SaveFailed;
                if p.before != result.active.is_some() {
                    self.request_print(p.before, true);
                }
                return;
            }
        };
    }

    pub(super) fn query_login(&mut self, change: Option<bool>) -> Task<Message> {
        if self.windows.reading() || self.desktop.is_none() || self.fixtures {
            return Task::none();
        }
        self.windows.sequence += 1;
        let ticket = self.windows.sequence;
        self.windows.reading = Some((ticket, change));
        worker(move || integration::login(change), move |l| Event::Login(ticket, l.unwrap_or(Login::Unknown)))
    }

    pub(super) fn windows_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Focus(id) if self.card.key.id == id && self.page == Page::Integration => {
                return self.query_login(None)
            }
            Event::Login(id, state) => {
                if let Some((expected, change)) = self.windows.reading {
                    if expected == id {
                        self.windows.reading = None;
                        self.windows.login = state;
                        self.windows.change_failed =
                            change.is_some_and(|on| state.editable() && on != state.enabled());
                    }
                }
            }
            Event::Opened(which, success) => self.windows.fallback = (!success).then_some(which),
            _ => {}
        }
        Task::none()
    }

    pub(super) fn integration_actions(&self) -> Vec<Intent> {
        use Intent::*;
        if self.page != Page::Integration {
            return vec![Open];
        }
        let mut actions = Vec::new();
        let w = &self.windows;
        if !w.busy() {
            let offered = w.offered(self.prefs);
            actions.push(Print(!offered));
            if offered {
                actions.push(Retry);
            }
        }
        actions.push(Settings(integration::Settings::Keyboard));
        if !w.reading() {
            if w.login.editable() {
                actions.push(Login(!w.login.enabled()));
            } else {
                actions.push(Refresh);
            }
            if w.login.enabled() {
                actions.push(Tray(!self.prefs.start_in_tray));
            }
        }
        actions.push(Settings(integration::Settings::Startup));
        actions.push(Back);
        actions
    }

    pub(super) fn windows_intent(&mut self, intent: Intent) -> Task<Message> {
        if self.fixtures
            || self.binding.is_some()
            || self.work.is_some()
            || self.card.active.is_some()
            || !self.integration_actions().contains(&intent)
        {
            return Task::none();
        }
        if intent == Intent::Open && self.page == Page::Settings {
            return self.show(Page::Integration);
        }
        if self.page != Page::Integration {
            return Task::none();
        }
        self.windows.focus = Some(intent);
        match intent {
            Intent::Back => return self.show(Page::Settings),
            Intent::Open => {}
            Intent::Print(enable) => self.request_print(enable, false),
            Intent::Retry => self.request_print(true, false),
            Intent::Settings(which) => {
                return worker(
                    move || integration::open_settings(which),
                    move |ok| Event::Opened(which, ok.unwrap_or(false)),
                )
            }
            Intent::Login(on) => return self.query_login(Some(on)),
            Intent::Refresh => return self.query_login(None),
            Intent::Tray(on) => {
                let next = Preferences { start_in_tray: on, ..self.prefs };
                self.windows.tray_save_failed = next.save(self.settings_file.as_deref()).is_err();
                if !self.windows.tray_save_failed {
                    self.prefs = next;
                    self.windows.focus = Some(Intent::Tray(!on));
                }
            }
        }
        Task::none()
    }

    pub(super) fn integration_key(
        &mut self,
        key: &keyboard::Key,
        mods: keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        use iced::widget::{operation::snap_to, scrollable::RelativeOffset};
        use keyboard::{key::Named, Key};
        if self.fixtures
            || !matches!(self.page, Page::Integration | Page::Settings | Page::Main | Page::Folded)
            || mods.command()
            || mods.alt()
        {
            return None;
        }
        if key == &Key::Named(Named::Escape) && self.page == Page::Integration {
            return Some(self.show(Page::Settings));
        }
        let items = self.integration_actions();
        if key == &Key::Named(Named::Tab) {
            let i = items.iter().position(|x| self.windows.focus == Some(*x));
            let n = items.len();
            let index = if mods.shift() {
                i.map_or(n - 1, |v| (v + n - 1) % n)
            } else {
                i.map_or(0, |v| (v + 1) % n)
            };
            let item = items[index];
            self.windows.focus = Some(item);
            return Some(if self.page == Page::Integration {
                let top = matches!(
                    item,
                    Intent::Print(_) | Intent::Retry | Intent::Settings(Settings::Keyboard) | Intent::Back
                );
                snap_to("windows-integration", if top { RelativeOffset::START } else { RelativeOffset::END })
            } else if self.page == Page::Settings {
                snap_to("windows-settings", RelativeOffset::END)
            } else {
                Task::none()
            });
        }
        if matches!(key, Key::Named(Named::Enter | Named::Space)) || key.as_ref() == Key::Character(" ") {
            if let Some(intent) = self.windows.focus {
                if matches!(self.page, Page::Main | Page::Folded) {
                    return Some(self.show(Page::Settings));
                }
                return Some(self.control(Control::Windows(intent)));
            }
        }
        None
    }
}
