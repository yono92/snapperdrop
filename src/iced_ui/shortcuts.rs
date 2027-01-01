use super::{keyboard, Binding, Shortcut, Trial};
use crate::preferences::Key;

pub(super) fn pressed(key: &keyboard::Key, mods: keyboard::Modifiers) -> Option<Shortcut> {
    use keyboard::{key::Named::*, Key as Input};
    if mods.difference(keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT | keyboard::Modifiers::ALT)
        != keyboard::Modifiers::NONE
    {
        return None;
    }
    let key = match key.as_ref() {
        Input::Character(s) if s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric() => {
            Key::Character(s.as_bytes()[0].to_ascii_uppercase().into())
        }
        Input::Named(k) => Key::Function(
            [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11]
                .iter()
                .position(|f| *f == k)? as u8
                + 1,
        ),
        _ => return None,
    };
    Some(Shortcut {
        primary: mods.command(),
        alt: mods.alt(),
        shift: mods.shift(),
        key,
    })
}

impl Trial {
    pub(super) fn save_preferences(&mut self) {
        self.notice = if self.prefs.save(self.settings_file.as_deref()).is_ok() {
            self.lang.saved()
        } else {
            self.lang.save_failed()
        };
    }

    pub(super) fn record_key(&mut self, which: Binding, key: &keyboard::Key, mods: keyboard::Modifiers) {
        use keyboard::key::Named::*;
        match key {
            keyboard::Key::Named(Control | Shift | Alt | Super | Meta | PrintScreen) => return,
            keyboard::Key::Named(Escape) => {
                self.recording = None;
                self.notice = "";
                return;
            }
            _ => {}
        }
        if let Some(key) = pressed(key, mods) {
            self.change_key(which, key);
        } else {
            self.notice = self.lang.invalid_key();
        }
    }

    pub(super) fn change_key(&mut self, which: Binding, key: Shortcut) {
        if !key.valid(which.index().is_some())
            && !(matches!(which, Binding::Video | Binding::Pause) && key == Shortcut::NONE)
        {
            self.notice = self.lang.invalid_key();
            return;
        }
        self.recording = None;
        let Some(next) = self.prefs.changed(which, key) else {
            self.notice = self.lang.duplicate();
            return;
        };
        if let Some(index) = which.index() {
            if !self.keys[index] || key != self.prefs.get(which) {
                if self.desktop.as_ref().is_some_and(|d| d.rebind(index, key)) {
                    self.binding = Some((which, key));
                    self.notice = self.lang.pending();
                    return;
                }
                self.notice = self.lang.busy_key();
                return;
            }
        }
        self.prefs = next;
        self.save_preferences();
    }

    pub(super) fn finish_binding(&mut self, ok: bool) {
        let Some((which, key)) = self.binding.take() else {
            return;
        };
        if !ok {
            self.notice = self.lang.busy_key();
            return;
        }
        if let (Some(index), Some(next)) = (which.index(), self.prefs.changed(which, key)) {
            if matches!(which, Binding::Video | Binding::Pause)
                && next.save(self.settings_file.as_deref()).is_err()
            {
                if let Some(owner) = &self.desktop {
                    owner.rebind(index, self.prefs.get(which));
                }
                self.notice = self.lang.video_key_failed();
                return;
            }
            self.keys[index] = key != Shortcut::NONE;
            self.prefs = next;
            if matches!(which, Binding::Video | Binding::Pause) {
                self.notice = self.lang.saved();
            } else {
                self.save_preferences();
            }
        }
    }
}
