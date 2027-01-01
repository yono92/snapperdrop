//! User preferences are separate from temporary image storage.
use crate::i18n::Language;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    #[default]
    System,
    English,
    Korean,
}

impl Locale {
    pub fn language(self) -> Language {
        match self {
            Self::English => Language::English,
            Self::Korean => Language::Korean,
            Self::System => Language::system(),
        }
    }
}

// Primary is Command on macOS and Control on Windows/Linux. Keep OS keycodes
// out of the settings file so the same combinations can be displayed elsewhere.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Key {
    Character(char),
    Function(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Shortcut {
    pub primary: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Key,
}

impl Shortcut {
    pub const NONE: Self = Self {
        primary: false,
        alt: false,
        shift: false,
        key: Key::Function(0),
    };
    pub fn valid(self, global: bool) -> bool {
        if !self.primary && !self.alt {
            return false;
        }
        match self.key {
            Key::Function(n) => (1..=11).contains(&n) && !(self.alt && n == 4),
            Key::Character(c) => {
                (c.is_ascii_uppercase() || c.is_ascii_digit())
                    && (!global || self.shift || (self.primary && self.alt))
            }
        }
    }

    pub fn label(self) -> String {
        let mut s = String::new();
        if self.primary {
            s.push_str(if cfg!(target_os = "macos") {
                "Cmd+"
            } else {
                "Ctrl+"
            });
        }
        if self.alt {
            s.push_str(if cfg!(target_os = "macos") {
                "Option+"
            } else {
                "Alt+"
            });
        }
        if self.shift {
            s.push_str("Shift+");
        }
        match self.key {
            Key::Character(c) => s.push(c),
            Key::Function(n) => s.push_str(&format!("F{n}")),
        }
        s
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub locale: Locale,
    pub auto_update_check: bool,
    pub keep_captures: bool,
    pub mcp_enabled: bool,
    pub mcp_recent: bool,
    pub mcp_groups: bool,
    #[cfg(windows)]
    pub print_screen_enabled: bool,
    #[cfg(windows)]
    pub start_in_tray: bool,
    pub capture: Shortcut,
    pub recent: Shortcut,
    pub copy: Shortcut,
    pub video_key: Shortcut,
    pub pause_key: Shortcut,
    pub(crate) video_format:crate::storage::video::Format,
    pub(crate) video_mode:crate::storage::video::Mode,
    pub(crate) guide_seen:bool,
    pub(crate) notes_version:Option<[u32;4]>,
    pub video_fps: crate::storage::video::Rate,
    pub video_quality: crate::storage::video::Rate,
    pub(crate) video_style: crate::storage::video::effects::Style,
    pub mcp_video: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    Capture,
    Recent,
    Copy,
    Video,
    Pause,
}

impl Binding {
    pub const ALL: [Self; 5] = [Self::Capture, Self::Recent, Self::Copy, Self::Video, Self::Pause];
    pub fn index(self) -> Option<usize> {
        match self {
            Self::Capture => Some(0),
            Self::Recent => Some(1),
            Self::Copy => None,
            Self::Video => Some(2),
            Self::Pause => Some(3),
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        let capture = Shortcut {
            primary: true,
            alt: false,
            shift: true,
            key: Key::Function(9),
        };
        Self {
            locale: Locale::System,
            auto_update_check: true,
            keep_captures: false,
            mcp_enabled: false,
            mcp_recent: false,
            mcp_groups: false,
            video_key: Shortcut::NONE,
            pause_key: Shortcut::NONE,
            guide_seen:false,notes_version:None,
            video_format:Default::default(),video_mode:Default::default(),
            video_fps: Default::default(),
            video_quality: Default::default(),
            video_style: Default::default(),
            mcp_video: false,
            #[cfg(windows)]
            print_screen_enabled: false,
            #[cfg(windows)]
            start_in_tray: true,
            capture,
            recent: Shortcut {
                key: Key::Function(10),
                ..capture
            },
            copy: Shortcut {
                key: Key::Character('C'),
                shift: false,
                ..capture
            },
        }
    }
}

impl Preferences {
    pub fn get(self, which: Binding) -> Shortcut {
        match which {
            Binding::Capture => self.capture,
            Binding::Recent => self.recent,
            Binding::Copy => self.copy,
            Binding::Video => self.video_key,
            Binding::Pause => self.pause_key,
        }
    }

    pub fn changed(mut self, which: Binding, key: Shortcut) -> Option<Self> {
        match which {
            Binding::Capture => self.capture = key,
            Binding::Recent => self.recent = key,
            Binding::Copy => self.copy = key,
            Binding::Video => self.video_key = key,
            Binding::Pause => self.pause_key = key,
        }
        self.valid().then_some(self)
    }

    pub fn global(self) -> [Shortcut; 4] {
        [self.capture, self.recent, self.video_key, self.pause_key]
    }

    fn valid(&self) -> bool {
        if self.video_format==crate::storage::video::Format::Gif{return false;}
        for key in [self.video_key, self.pause_key] {
            if key != Shortcut::NONE
                && (!key.valid(true)
                    || [self.capture, self.recent, self.copy].contains(&key)
                    || self.video_key == self.pause_key)
            {
                return false;
            }
        }
        self.capture.valid(true)
            && self.recent.valid(true)
            && self.copy.valid(false)
            && self.capture != self.recent
            && self.capture != self.copy
            && self.recent != self.copy
    }

    pub fn path() -> Option<PathBuf> {
        #[cfg(windows)]
        let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        #[cfg(target_os = "macos")]
        let base = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
        #[cfg(not(any(windows, target_os = "macos")))]
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))?;
        base.is_absolute()
            .then(|| base.join("SnapperDrop").join("settings.json"))
    }

    pub(crate) fn read(path:Option<&Path>)->io::Result<Option<Self>>{
        let path=path.ok_or(io::ErrorKind::NotFound)?;
        let file=match fs::File::open(path){
            Err(e) if e.kind()==io::ErrorKind::NotFound && fs::symlink_metadata(path).is_err()=>return Ok(None),
            other=>other?
        };
        if file.metadata()?.len()>8192 || !file.metadata()?.is_file(){return Err(io::ErrorKind::InvalidData.into())}
        let value=serde_json::from_reader::<_,Self>(file)?;
        if !value.valid(){return Err(io::ErrorKind::InvalidData.into())}
        Ok(Some(value))
    }
    pub fn load(path: Option<&Path>) -> Self {
        Self::read(path).ok().flatten().unwrap_or_default()
    }

    pub fn save(&self, path: Option<&Path>) -> io::Result<()> {
        let path = path.ok_or(io::ErrorKind::NotFound)?;
        // A fallback value is never permission to overwrite a damaged settings file.
        Self::read(Some(path))?;
        if !self.valid(){return Err(io::ErrorKind::InvalidInput.into())}
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut tmp, self)?;
        tmp.flush()?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn preview4_preferences_migrate_without_enabling_new_keys() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings.json");
        let mut prefs = Preferences {
            locale: Locale::English,
            auto_update_check: false,
            ..Default::default()
        };
        prefs.capture.key = Key::Function(7);
        let mut old = serde_json::to_value(prefs).unwrap();
        old.as_object_mut().unwrap().remove("print_screen_enabled");
        old.as_object_mut().unwrap().remove("start_in_tray");
        fs::write(&path, old.to_string()).unwrap();
        let migrated = Preferences::load(Some(&path));
        assert_eq!(migrated, prefs);
        assert!(!migrated.print_screen_enabled && migrated.start_in_tray);
        prefs.start_in_tray = false;
        prefs.print_screen_enabled = true;
        prefs.save(Some(&path)).unwrap();
        assert_eq!(Preferences::load(Some(&path)), prefs);
    }
    #[test]
    fn preferences_roundtrip_and_recover_from_bad_settings() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("settings.json");
        let p = Some(path.as_path());
        let mut prefs = Preferences::default();
        assert_eq!(Preferences::load(p), prefs);
        fs::write(&path, r#"{"locale":"korean"}"#).unwrap();
        let migrated = Preferences::load(p);
        assert_eq!(migrated.locale, Locale::Korean);
        assert!(migrated.auto_update_check);
        prefs.auto_update_check = false;
        prefs.save(p).unwrap();
        prefs.locale = Locale::English;
        prefs.recent.key = Key::Character('R');
        prefs.save(p).unwrap();
        assert_eq!(Preferences::load(p), prefs);
        prefs.capture = prefs.recent;
        fs::write(&path, serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(Preferences::load(p), Preferences::default());
        fs::write(&path, "{").unwrap();
        assert_eq!(Preferences::load(p), Preferences::default());
        assert!(prefs.save(None).is_err());
    }
    #[test]
    fn reject_duplicates_reserved_keys_and_plain_global_typing() {
        let p = Preferences::default();
        assert!(p.changed(Binding::Capture, p.recent).is_none());
        assert!(p.changed(Binding::Copy, p.capture).is_none());
        assert!(!p.copy.valid(true));
        for key in [Key::Function(0), Key::Function(12), Key::Character(' ')] {
            assert!(!Shortcut { key, ..p.capture }.valid(true));
        }
        assert!(!Shortcut {
            key: Key::Function(4),
            alt: true,
            ..p.capture
        }
        .valid(true));
        assert!(Shortcut {
            key: Key::Character('R'),
            ..p.capture
        }
        .valid(true));
    }
}
