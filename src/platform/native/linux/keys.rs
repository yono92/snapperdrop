//! A replacement owns a separate X connection. If any lock-mask grab
//! conflicts, all tentative grabs disappear and the previous binding stays live.
use super::{Events, Signal};
use crate::preferences::{Key, Shortcut};
use rustix::event::{poll, PollFd, PollFlags};
use std::{os::unix::net::UnixStream, sync::Mutex, thread};
use x11rb::{
    connection::Connection,
    protocol::{
        xkb::{self, ConnectionExt as _},
        xproto::*,
        Event,
    },
    rust_connection::RustConnection,
};

pub(crate) struct Bindings {
    slots: Mutex<[Option<Grab>; 4]>,
    events: Events,
}

impl Bindings {
    pub(crate) fn open(events: Events) -> Option<Self> {
        Some(Self {
            slots: Mutex::default(),
            events,
        })
    }

    pub(crate) fn replace(&self, index: usize, key: Shortcut) -> bool {
        if index >= 4 {
            return false;
        }
        if index >= 2 && key == Shortcut::NONE {
            let Ok(mut slots) = self.slots.lock() else {
                return false;
            };
            slots[index] = None;
            return true;
        }
        let action = Signal::shortcut(index);
        if !key.valid(true) {
            return false;
        }
        let Ok(mut slots) = self.slots.lock() else {
            return false;
        };
        if slots[index].as_ref().is_some_and(|grab| grab.key == key) {
            return true;
        }
        let Ok(next) = Grab::new(key, action, self.events.clone()) else {
            return false;
        };
        slots[index] = Some(next);
        true
    }
}

struct Grab {
    key: Shortcut,
    stop: UnixStream,
    worker: Option<thread::JoinHandle<()>>,
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn keysym(key: Key) -> u32 {
    match key {
        Key::Function(n) => 0xffbd + u32::from(n),
        Key::Character(c) => u32::from(c.to_ascii_lowercase()),
    }
}

impl Grab {
    fn new(key: Shortcut, action: Signal, events: Events) -> Result<Self> {
        let (conn, index) = x11rb::connect(None)?;
        let setup = conn.setup();
        let root = setup.roots[index].root;
        let first = setup.min_keycode;
        let mapping = conn
            .get_keyboard_mapping(first, setup.max_keycode - first + 1)?
            .reply()?;
        let group = usize::from(mapping.keysyms_per_keycode).max(1);
        let offset = mapping
            .keysyms
            .chunks(group)
            .position(|symbols| symbols.contains(&keysym(key.key)))
            .ok_or("unmapped key")?;
        let code = first + offset as u8;
        let mut mods = ModMask::default();
        if key.primary {
            mods |= ModMask::CONTROL;
        }
        if key.alt {
            mods |= ModMask::M1;
        }
        if key.shift {
            mods |= ModMask::SHIFT;
        }
        let repeat = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
        conn.xkb_use_extension(1, 0)?.reply()?;
        conn.xkb_per_client_flags(
            xkb::ID::USE_CORE_KBD.into(),
            repeat,
            repeat,
            Default::default(),
            Default::default(),
            Default::default(),
        )?
        .reply()?;
        let variants = [
            mods,
            mods | ModMask::LOCK,
            mods | ModMask::M2,
            mods | ModMask::LOCK | ModMask::M2,
        ];
        for mask in variants {
            conn.grab_key(false, root, mask, code, GrabMode::ASYNC, GrabMode::ASYNC)?
                .check()?;
        }
        let (stop, wake) = UnixStream::pair()?;
        let worker = thread::Builder::new().name("snapper-key".into()).spawn(move || {
            let _ = listen(&conn, wake, code, action, events);
            for mask in variants {
                if let Ok(cookie) = conn.ungrab_key(code, root, mask) {
                    let _ = cookie.check();
                }
            }
        })?;
        Ok(Self {
            key,
            stop,
            worker: Some(worker),
        })
    }
}

fn listen(conn: &RustConnection, wake: UnixStream, code: u8, action: Signal, events: Events) -> Result<()> {
    let mut pressed = false;
    let mut fds = [
        PollFd::new(conn.stream(), PollFlags::IN),
        PollFd::new(&wake, PollFlags::IN),
    ];
    loop {
        while let Some(event) = conn.poll_for_event()? {
            match event {
                Event::KeyPress(e) if e.detail == code && !pressed => {
                    pressed = true;
                    let _ = events.unbounded_send(action);
                }
                Event::KeyRelease(e) if e.detail == code => pressed = false,
                _ => {}
            }
        }
        if let Err(err) = poll(&mut fds, None) {
            if err == rustix::io::Errno::INTR {
                continue;
            }
            return Err(err.into());
        }
        if !fds[1].revents().is_empty() {
            return Ok(());
        }
    }
}

impl Drop for Grab {
    fn drop(&mut self) {
        let _ = self.stop.shutdown(std::net::Shutdown::Both);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[test]
fn maps_x11_letters_digits_and_function_keys() {
    assert_eq!(keysym(Key::Function(9)), 0xffc6);
    assert_eq!(keysym(Key::Character('R')), u32::from(b'r'));
    assert_eq!(keysym(Key::Character('6')), u32::from(b'6'));
}

#[test]
#[ignore = "Registers shortcuts on the isolated Xvfb test display"]
fn isolated_x11_conflict_preserves_existing_registration() {
    assert_eq!(std::env::var("SNAPPERDROP_XVFB").as_deref(), Ok("isolated"));
    assert!(!super::wayland());
    let prefs = super::Preferences::default();
    let (events, _rx) = iced::futures::channel::mpsc::unbounded();
    let keys = Bindings::open(events.clone()).unwrap();
    let other = Bindings::open(events.clone()).unwrap();
    assert!(keys.replace(0, prefs.capture));
    assert!(other.replace(1, prefs.recent));
    assert!(!keys.replace(0, prefs.recent));
    assert!(!other.replace(1, prefs.capture));
    drop(other);
    assert!(keys.replace(0, prefs.recent));
    let remaining = Bindings::open(events).unwrap();
    assert!(remaining.replace(0, prefs.capture));
}
