use super::{Events, Signal};
use crate::preferences::Shortcut;
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::sync::{Arc, Mutex};

pub(crate) struct Bindings {
    manager: GlobalHotKeyManager,
    live: Arc<Mutex<[Option<HotKey>; 4]>>,
}

impl Bindings {
    pub(crate) fn open(events: Events) -> Option<Self> {
        let manager = GlobalHotKeyManager::new().ok()?;
        let live = Arc::new(Mutex::new([None::<HotKey>; 4]));
        let current = live.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state != HotKeyState::Pressed {
                return;
            }
            let Ok(keys) = current.lock() else {
                return;
            };
            if let Some(i) = keys
                .iter()
                .position(|key| key.is_some_and(|k| k.id() == event.id))
            {
                let _ = events.unbounded_send(Signal::shortcut(i));
            }
        }));
        Some(Self { manager, live })
    }

    pub(crate) fn replace(&self, index: usize, key: Shortcut) -> bool {
        if (2..4).contains(&index) && key == Shortcut::NONE {
            let Ok(mut keys) = self.live.lock() else {
                return false;
            };
            if keys[index].is_some_and(|k| self.manager.unregister(k).is_err()) {
                return false;
            }
            keys[index] = None;
            return true;
        }
        if index >= 4 || !key.valid(true) {
            return false;
        }
        let Ok(next) = key.label().parse::<HotKey>() else {
            return false;
        };
        let Ok(previous) = self.live.lock().map(|keys| keys[index]) else {
            return false;
        };
        if previous == Some(next) {
            return true;
        }
        if self.manager.register(next).is_err() {
            return false;
        }
        if previous.is_some_and(|old| self.manager.unregister(old).is_err()) {
            let _ = self.manager.unregister(next);
            return false;
        }
        let Ok(mut keys) = self.live.lock() else {
            return false;
        };
        keys[index] = Some(next);
        true
    }
}

impl Drop for Bindings {
    fn drop(&mut self) {
        if let Ok(mut live) = self.live.lock() {
            let keys = std::mem::take(&mut *live);
            drop(live);
            for key in keys.into_iter().flatten() {
                let _ = self.manager.unregister(key);
            }
        }
    }
}

#[cfg(test)]
use crate::preferences::Preferences;
#[test]
fn primary_key_is_native_and_option_and_function_keys_are_supported() {
    use global_hotkey::hotkey::Modifiers;
    let p = Preferences::default();
    let key = Shortcut {
        alt: true,
        ..p.capture
    }
    .label()
    .parse::<HotKey>()
    .unwrap();
    assert!(key.mods.contains(Modifiers::ALT | Modifiers::SHIFT));
    assert!(key.mods.contains(Modifiers::META));
    for c in "AZ09".chars() {
        let shortcut = Shortcut {
            key: crate::preferences::Key::Character(c),
            ..p.capture
        };
        assert!(shortcut.label().parse::<HotKey>().is_ok());
    }
}
