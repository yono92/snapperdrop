//! Optional X11 shortcut badges for an explicitly selected window.
//! Never subscribe to text, key events or clipboard data. Resolve focus on
//! the accessibility bus before sampling the small gesture allowlist.
use super::*;
use crate::storage::video::effects::{Focus, Gesture};
use ashpd::zbus::{self, Connection as Bus, OwnedObjectPath};
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

type Object = (String, OwnedObjectPath);
const ROOT: &str = "/org/a11y/atspi/accessible/root";
const IFACE: &str = "org.a11y.atspi.Accessible";
const REGISTRY: &str = "org.a11y.atspi.Registry";

async fn connect() -> Option<Bus> {
    let session = Bus::session().await.ok()?;
    let address: String = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    if !address.starts_with("unix:") {
        return None;
    }
    zbus::connection::Builder::address(address.parse::<zbus::Address>().ok()?)
        .build()
        .await
        .ok()
}

async fn children(bus: &Bus, name: &str, path: &str) -> Option<Vec<Object>> {
    bus.call_method(Some(name), path, Some(IFACE), "GetChildren", &())
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()
}

async fn application(bus: &Bus, pid: u32) -> Option<String> {
    for (name, _) in children(bus, REGISTRY, ROOT).await?.into_iter().take(128) {
        if !name.starts_with(':') {
            continue;
        }
        let Ok(reply) = bus
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "GetConnectionUnixProcessID",
                &(name.as_str(),),
            )
            .await
        else {
            continue;
        };
        if reply.body().deserialize::<u32>().ok() == Some(pid) {
            return Some(name);
        }
    }
    None
}

fn eligible(bits: u32, role: &str) -> bool {
    // AT-SPI StateType flags. Reject editable, defunct and multiline controls.
    bits & (1 << 12) != 0
        && bits & ((1 << 6) | (1 << 7) | (1 << 17)) == 0
        && matches!(
            role,
            "push button"
                | "check box"
                | "radio button"
                | "list"
                | "list item"
                | "tree"
                | "tree item"
                | "page tab"
                | "menu item"
                | "toggle button"
                | "icon"
        )
}
async fn focused(bus: &Bus, name: &str, path: &str) -> Option<bool> {
    let state: Vec<u32> = bus
        .call_method(Some(name), path, Some(IFACE), "GetState", &())
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    let bits = *state.first()?;
    if bits & (1 << 12) == 0 {
        return Some(false);
    }
    let role: String = bus
        .call_method(Some(name), path, Some(IFACE), "GetRoleName", &())
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    eligible(bits, &role).then_some(true)
}

// A process may own several windows. A focused control must also be
// wholly inside the chosen drawable, in screen coordinates.
async fn contained(bus: &Bus, name: &str, path: &str, region: (i32, i32, i32, i32)) -> Option<bool> {
    let (x, y, w, h): (i32, i32, i32, i32) = bus
        .call_method(
            Some(name),
            path,
            Some("org.a11y.atspi.Component"),
            "GetExtents",
            &(0u32,),
        )
        .await
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    Some(
        w > 0
            && h > 0
            && x >= region.0
            && y >= region.1
            && x.checked_add(w)? <= region.2
            && y.checked_add(h)? <= region.3,
    )
}

async fn find(bus: &Bus, name: &str) -> Option<OwnedObjectPath> {
    let mut pending = VecDeque::from(children(bus, name, ROOT).await?);
    for _ in 0..96 {
        let (owner, path) = pending.pop_front()?;
        if owner != name {
            continue;
        }
        if focused(bus, name, path.as_str()).await? {
            return Some(path);
        }
        if pending.len() < 96 {
            pending.extend(
                children(bus, name, path.as_str())
                    .await?
                    .into_iter()
                    .take(96 - pending.len()),
            );
        }
    }
    None
}

// A window manager may wrap the client. Only accept a focus path which
// actually terminates at the selected XID and has a client PID.
fn owner(conn: &RustConnection, target: Window, atom: Atom) -> Option<(Window, u32)> {
    let at = conn.get_input_focus().ok()?.reply().ok()?.focus;
    let mut current = at;
    let mut pid = None;
    for _ in 0..10 {
        if current <= 1 {
            return None;
        }
        let property = conn
            .get_property(false, current, atom, AtomEnum::CARDINAL, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        if let Some(id) = property.value32().and_then(|mut v| v.next()) {
            if id == 0 || id == std::process::id() || pid.is_some_and(|p| p != id) {
                return None;
            }
            pid = Some(id);
        }
        if current == target {
            return Some((at, pid?));
        }
        current = conn.query_tree(current).ok()?.reply().ok()?.parent;
    }
    None
}

fn gesture(mask: KeyButMask, down: impl Fn(u32) -> bool) -> Option<Gesture> {
    use Gesture::*;
    if mask.intersects(KeyButMask::SHIFT | KeyButMask::MOD4 | KeyButMask::MOD5) {
        return None;
    }
    let choices: &[(u32, Gesture)] = match (
        mask.contains(KeyButMask::CONTROL),
        mask.contains(KeyButMask::MOD1),
    ) {
        (true, true) => return None,
        (true, false) => &[
            (99, Copy),
            (118, Paste),
            (122, Undo),
            (120, Cut),
            (121, Redo),
            (97, SelectAll),
            (115, Save),
            (102, Find),
        ],
        (false, true) => &[(0xff51, Back), (0xff53, Forward)],
        (false, false) => &[
            (0xff0d, Enter),
            (0xff1b, Esc),
            (0xff09, Tab),
            (0xff51, Left),
            (0xff52, Up),
            (0xff53, Right),
            (0xff54, Down),
        ],
    };
    let mut selected = choices.iter().filter(|(symbol, _)| down(*symbol));
    let key = selected.next()?.1;
    selected.next().is_none().then_some(key)
}

pub(super) struct Inspector {
    bus: Bus,
    runtime: tokio::runtime::Runtime,
    atom: Atom,
    first: u8,
    symbols: Vec<u32>,
    cached: Option<(u32, String, OwnedObjectPath)>,
    next: Instant,
    id: u64,
}
impl Inspector {
    pub(super) fn new(conn: &RustConnection) -> Option<Self> {
        let runtime = super::super::runtime().ok()?;
        let bus = runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(700), connect())
                .await
                .ok()?
        })?;
        let atom = conn.intern_atom(false, b"_NET_WM_PID").ok()?.reply().ok()?.atom;
        let first = conn.setup().min_keycode;
        let map = conn
            .get_keyboard_mapping(first, conn.setup().max_keycode - first + 1)
            .ok()?
            .reply()
            .ok()?;
        let symbols = map
            .keysyms
            .chunks(usize::from(map.keysyms_per_keycode).max(1))
            .map(|row| row[0])
            .collect();
        Some(Self {
            bus,
            runtime,
            atom,
            first,
            symbols,
            cached: None,
            next: Instant::now(),
            id: 0,
        })
    }

    pub(super) fn clear(&mut self) {
        self.cached = None;
    }
    pub(super) fn sample(&mut self, conn: &RustConnection, target: Window) -> Option<Focus> {
        let Some(bound) = owner(conn, target, self.atom) else {
            self.clear();
            return None;
        };
        let pid = bound.1;
        let bus = &self.bus;
        if self.cached.as_ref().is_none_or(|entry| entry.0 != pid) {
            if Instant::now() < self.next {
                return None;
            }
            self.next = Instant::now() + Duration::from_millis(200);
            self.cached = self.runtime.block_on(async {
                tokio::time::timeout(Duration::from_millis(32), async {
                    let name = application(bus, pid).await?;
                    let path = find(bus, &name).await?;
                    Some((pid, name, path))
                })
                .await
                .ok()?
            });
            self.id = self.id.wrapping_add(1);
        }
        let (_, name, path) = self.cached.as_ref()?;
        let geom = conn.get_geometry(target).ok()?.reply().ok()?;
        let pos = conn
            .translate_coordinates(target, geom.root, 0, 0)
            .ok()?
            .reply()
            .ok()?;
        if !pos.same_screen {
            return None;
        }
        let (x, y) = (i32::from(pos.dst_x), i32::from(pos.dst_y));
        let region = (x, y, x + i32::from(geom.width), y + i32::from(geom.height));
        let check = || {
            self.runtime.block_on(async {
                matches!(
                    tokio::time::timeout(Duration::from_millis(12), async {
                        if !focused(bus, name, path.as_str()).await? {
                            return None;
                        }
                        contained(bus, name, path.as_str(), region).await
                    })
                    .await,
                    Ok(Some(true))
                )
            })
        };
        if !check() {
            self.clear();
            return None;
        }
        let mask = conn.query_pointer(target).ok()?.reply().ok()?.mask;
        // Read the transient pressed-state bitmap only after focus validation.
        // Never queue it or convert it to text. Only named actions leave this scope.
        let key = {
            let state = conn.query_keymap().ok()?.reply().ok()?;
            gesture(mask, |sym| {
                self.symbols.iter().enumerate().any(|(offset, value)| {
                    let k = offset + usize::from(self.first);
                    *value == sym && (state.keys[k / 8] & (1 << (k % 8))) != 0
                })
            })
        };
        if (key.is_some() && !check()) || owner(conn, target, self.atom) != Some(bound) {
            self.clear();
            return None;
        }
        Some(Focus {
            id: self.id,
            gesture: key,
        })
    }
}

#[test]
fn shortcut_scope_rejects_typing_altgr_and_passwords() {
    let focus = 1 << 12;
    assert!(eligible(focus, "push button"));
    assert!(!eligible(focus, "password text"));
    assert!(!eligible(focus | 1 << 7, "list item"));
    assert!(!eligible(0, "list"));
    assert_eq!(gesture(KeyButMask::default(), |code| code == 99), None);
    assert_eq!(
        gesture(KeyButMask::CONTROL, |code| code == 99),
        Some(Gesture::Copy)
    );
    assert_eq!(
        gesture(KeyButMask::CONTROL | KeyButMask::MOD1, |code| code == 99),
        None
    );
    assert_eq!(gesture(KeyButMask::CONTROL, |_| true), None);
}
