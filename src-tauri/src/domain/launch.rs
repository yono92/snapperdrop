use super::Code;
use serde::{Deserialize, Serialize};
use std::ffi::OsStr;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_accepts_only_unambiguous_commands() {
        assert_eq!(parse(std::iter::empty::<String>()), Some(Action::Recent));
        assert_eq!(parse(["--capture"]), Some(Action::Capture));
        assert_eq!(parse(["--recent"]), Some(Action::Recent));
        for bad in [
            vec!["--capture", "--recent"], vec!["--capture", "photo.png"], vec!["--capture=x"],
            vec!["--fixtures=1"], vec!["file:///tmp/a"], vec!["--RECENT"], vec![""],
        ] {
            assert_eq!(parse(bad), None);
        }
    }

    #[test]
    fn ready_releases_one_request_and_never_replays_it() {
        let mut boot = Launch::new(Some(Action::Recent));
        assert_eq!(boot.request(Action::Capture), None);
        assert_eq!(boot.request(Action::Recent), None);
        assert_eq!(boot.request(Action::Capture), None);
        assert_eq!(boot.ready(), Some(Action::Capture));
        assert_eq!(boot.ready(), None);
        assert_eq!(boot.request(Action::Recent), Some(Action::Recent));
        let mut capture = Launch::new(Some(Action::Capture));
        assert_eq!(capture.ready(), Some(Action::Capture));
        assert!(!capture.cancel_delayed_capture());
        let mut late = Launch::new(Some(Action::Capture));
        assert!(late.cancel_delayed_capture());
        assert_eq!(late.ready(), None);
        assert_eq!(late.request(Action::Capture), Some(Action::Capture));
    }

    #[test]
    fn a_shortcut_conflict_is_independent_and_retry_is_single_use() {
        let mut status = Status::new(false);
        status.recent = Key::active("Ctrl+Shift+F10");
        assert_eq!(status.retry(Action::Capture), Err(Code::InvalidSelection));
        status.capture = Key::conflict("Ctrl+Shift+F7");
        assert_eq!(status.retry(Action::Capture), Ok(()));
        assert_eq!(status.retry(Action::Capture), Err(Code::InvalidSelection));
        assert_eq!(status.recent.state, KeyState::Active);
        let mut portal = Status::new(true);
        portal.capture = Key::conflict("Ctrl+Shift+F7");
        assert!(portal.retry(Action::Capture).is_err());
        assert_eq!(Key::active("  ").state, KeyState::Unavailable);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Action { Capture, Recent }

pub fn parse(args: impl IntoIterator<Item = impl AsRef<OsStr>>) -> Option<Action> {
    let mut iter = args.into_iter();
    let Some(arg) = iter.next() else { return Some(Action::Recent); };
    if iter.next().is_some() { return None; }
    match arg.as_ref().to_str()? {
        "--capture" => Some(Action::Capture),
        "--recent" => Some(Action::Recent),
        _ => None,
    }
}

pub struct Launch {
    ready: bool,
    queued: Option<Action>,
    suppress: bool,
}

impl Launch {
    pub fn new(queued: Option<Action>) -> Self { Self { ready: false, queued, suppress: false } }

    pub fn suppress_startup(&mut self) {
        if self.ready { return; }
        self.queued = None;
        self.suppress = true;
    }

    pub fn ready(&mut self) -> Option<Action> {
        self.ready = true;
        self.queued.take()
    }

    pub fn cancel_delayed_capture(&mut self) -> bool {
        if self.ready || self.queued != Some(Action::Capture) { return false; }
        self.queued = None;
        true
    }

    pub fn request(&mut self, action: Action) -> Option<Action> {
        if self.ready { return Some(action); }
        if self.suppress { return None; }
        // 초기화 중 호출은 최대 한 번으로 합친다. 명시적인 촬영을 우선한다.
        if self.queued.is_none() || action == Action::Capture { self.queued = Some(action); }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeyState {
    Pending, Active, Conflict, Unavailable,
    #[cfg(target_os = "linux")]
    Denied,
    #[cfg(target_os = "linux")]
    Closed,
}

#[derive(Clone, Serialize)]
pub struct Key {
    pub state: KeyState,
    pub label: Option<String>,
    pub alternative: Option<String>,
}

impl Key {
    pub fn state(state: KeyState) -> Self {
        Self { state, label: None, alternative: None }
    }

    pub fn active(label: &str) -> Self {
        let value: String = label.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        if value.is_empty() { return Self::state(KeyState::Unavailable); }
        Self { state: KeyState::Active, label: Some(value), alternative: None }
    }

    pub fn conflict(alternative: &str) -> Self {
        Self { state: KeyState::Conflict, label: None, alternative: Some(alternative.to_owned()) }
    }
}

#[derive(Clone, Serialize)]
pub struct Status {
    pub updates: bool,
    pub tray: bool,
    pub wayland: bool,
    pub capture: Key,
    pub recent: Key,
}

impl Status {
    pub fn new(wayland: bool) -> Self {
        Self {
            tray: false, updates: false, wayland, capture: Key::state(KeyState::Pending),
            recent: Key::state(KeyState::Pending),
        }
    }

    pub fn key(&mut self, action: Action) -> &mut Key {
        match action {
            Action::Capture => &mut self.capture,
            Action::Recent => &mut self.recent,
        }
    }

    pub fn retry(&mut self, action: Action) -> Result<(), Code> {
        if self.wayland || self.key(action).alternative.is_none() {
            return Err(Code::InvalidSelection);
        }
        *self.key(action) = Key::state(KeyState::Pending);
        Ok(())
    }
}
