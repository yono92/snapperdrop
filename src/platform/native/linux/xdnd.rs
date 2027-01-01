//! Xdnd source for an Iced card. Leave the original pointer grab with winit.
use super::Outcome;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
    CURRENT_TIME, NONE,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

// The library permits exactly one active transfer.
static CANCEL: AtomicBool = AtomicBool::new(false);
pub(super) fn arm() {
    CANCEL.store(false, Ordering::Release);
}
pub(super) fn cancel() {
    CANCEL.store(true, Ordering::Release);
}

x11rb::atom_manager! {
    Atoms: AtomCookies {
        XdndAware, XdndProxy, XdndEnter, XdndPosition, XdndStatus, XdndLeave,
        XdndDrop, XdndFinished, XdndSelection, XdndActionCopy, XdndActionList,
        TARGETS, UriList: b"text/uri-list",
    }
}

#[derive(Copy, Clone, PartialEq, Eq)]
struct Target {
    window: Window,
    proxy: Window,
    version: u32,
}

struct Source {
    conn: RustConnection,
    root: Window,
    window: Window,
    atoms: Atoms,
}

impl Source {
    fn property(&self, win: Window, key: Atom, ty: AtomEnum) -> Result<Option<u32>> {
        let reply = self.conn.get_property(false, win, key, ty, 0, 1)?.reply()?;
        Ok(reply.value32().and_then(|mut v| v.next()))
    }

    fn target(&self, mut child: Window) -> Result<Option<Target>> {
        let a = &self.atoms;
        for _ in 0..32 {
            if child == NONE {
                break;
            }
            let proxy = match self.property(child, a.XdndProxy, AtomEnum::WINDOW)? {
                Some(p) if p != NONE && self.property(p, a.XdndProxy, AtomEnum::WINDOW)? == Some(p) => p,
                _ => child,
            };
            if let Some(version @ 3..) = self.property(proxy, a.XdndAware, AtomEnum::ATOM)? {
                return Ok(Some(Target { window: child, proxy, version: version.min(5) }));
            }
            child = self.conn.query_pointer(child)?.reply()?.child;
        }
        Ok(None)
    }

    fn message(&self, target: Target, kind: Atom, data: [u32; 4]) -> Result<()> {
        let event = ClientMessageEvent::new(
            32,
            target.window,
            kind,
            [self.window, data[0], data[1], data[2], data[3]],
        );
        self.conn.send_event(false, target.proxy, EventMask::NO_EVENT, event)?;
        self.conn.flush()?;
        Ok(())
    }

    fn selection(&self, e: SelectionRequestEvent, list: Option<&[u8]>) -> Result<bool> {
        let a = &self.atoms;
        let mut property = if e.property == NONE { e.target } else { e.property };
        let mut served = false;
        if e.selection != a.XdndSelection || e.owner != self.window {
            return Ok(false);
        }
        if e.target == a.TARGETS {
            self.conn.change_property32(
                PropMode::REPLACE,
                e.requestor,
                property,
                AtomEnum::ATOM,
                &[a.TARGETS, a.UriList],
            )?;
        } else if let Some(bytes) = list.filter(|_| e.target == a.UriList) {
            self.conn
                .change_property8(PropMode::REPLACE, e.requestor, property, a.UriList, bytes)?
                .check()?;
            served = true;
        } else {
            property = NONE;
        }
        self.conn.send_event(
            false,
            e.requestor,
            EventMask::NO_EVENT,
            SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: e.time,
                requestor: e.requestor,
                selection: e.selection,
                target: e.target,
                property,
            },
        )?;
        self.conn.flush()?;
        Ok(served)
    }
}

pub(super) fn send(list: &[u8]) -> Result<Outcome> {
    let (conn, index) = x11rb::connect(None)?;
    let root = conn.setup().roots[index].root;
    if !conn.query_pointer(root)?.reply()?.mask.contains(KeyButMask::BUTTON1) {
        return Ok(Outcome::Cancelled);
    }
    let atoms = Atoms::new(&conn)?.reply()?;
    let window = conn.generate_id()?;
    conn.create_window(
        0,
        window,
        root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_ONLY,
        0,
        &CreateWindowAux::default(),
    )?
    .check()?;
    conn.change_property32(
        PropMode::REPLACE,
        window,
        atoms.XdndActionList,
        AtomEnum::ATOM,
        &[atoms.XdndActionCopy],
    )?;
    conn.set_selection_owner(window, atoms.XdndSelection, CURRENT_TIME)?.check()?;
    if conn.get_selection_owner(atoms.XdndSelection)?.reply()?.owner != window {
        return Ok(Outcome::Failed);
    }
    let src = Source { conn, root, window, atoms };
    let a = &src.atoms;
    let mut target: Option<Target> = None;
    let mut position = None;
    let mut accepted = false;
    let mut sent = false;
    let mut dropped = false;
    let mut requested_uris = false;
    let mut released_to = None;
    let mut recheck = None;
    let mut deadline = Instant::now() + Duration::from_secs(120);
    while Instant::now() < deadline {
        while let Some(event) = src.conn.poll_for_event()? {
            match event {
                Event::SelectionClear(_) => return Ok(Outcome::Cancelled),
                Event::SelectionRequest(e) => {
                    if e.target == a.UriList && target.is_some() {
                        requested_uris = true;
                    }
                    sent |= src.selection(e, (released_to.is_some() || dropped).then_some(list))?;
                }
                Event::ClientMessage(e) if e.window == window && e.format == 32 => {
                    let data = e.data.as_data32();
                    let Some(to) = target.filter(|t| t.window == data[0]) else { continue };
                    if e.type_ == a.XdndStatus && !dropped {
                        accepted = data[1] & 1 != 0 && data[4] == a.XdndActionCopy;
                    } else if e.type_ == a.XdndFinished && dropped {
                        let copied = to.version < 5 || (data[1] & 1 != 0 && data[2] == a.XdndActionCopy);
                        return Ok(if copied && sent { Outcome::Dropped } else { Outcome::Cancelled });
                    }
                }
                _ => {}
            }
        }
        if !dropped {
            if CANCEL.load(Ordering::Acquire) {
                if let Some(to) = target {
                    src.message(to, a.XdndLeave, [0; 4])?;
                }
                return Ok(Outcome::Cancelled);
            }
            if let Some((to, xy)) = released_to {
                // Keep the destination fixed after release, even if the pointer moves.
                if accepted {
                    src.message(to, a.XdndDrop, [0, CURRENT_TIME, 0, 0])?;
                    dropped = true;
                    deadline = Instant::now() + Duration::from_secs(10);
                } else if sent && recheck.is_some_and(|time| Instant::now() >= time) {
                    // Recheck once after the file manager has inspected the list.
                    src.message(to, a.XdndPosition, [0, xy, CURRENT_TIME, a.XdndActionCopy])?;
                    recheck = None;
                }
                std::thread::sleep(Duration::from_millis(8));
                continue;
            }
            let pointer = src.conn.query_pointer(src.root)?.reply()?;
            let xy = (u32::from(pointer.root_x as u16) << 16) | u32::from(pointer.root_y as u16);
            let down = pointer.mask.contains(KeyButMask::BUTTON1);
            if position != Some(xy) || !down {
                let next = src.target(pointer.child)?;
                if target != next {
                    if let Some(old) = target {
                        src.message(old, a.XdndLeave, [0; 4])?;
                    }
                    accepted = false;
                    requested_uris = false;
                    target = next;
                    if let Some(to) = target {
                        src.message(to, a.XdndEnter, [to.version << 24, a.UriList, 0, 0])?;
                    }
                }
                if let Some(to) = target {
                    if down {
                        src.message(to, a.XdndPosition, [0, xy, CURRENT_TIME, a.XdndActionCopy])?;
                    } else if accepted && !requested_uris {
                        src.message(to, a.XdndDrop, [0, CURRENT_TIME, 0, 0])?;
                        dropped = true;
                        deadline = Instant::now() + Duration::from_secs(10);
                    } else if requested_uris {
                        // Firefox accepts the drag even when its preflight URI request
                        // was refused. It caches that empty response until a fresh Enter.
                        // Renew the offer on release for both Firefox and GTK.
                        accepted = false;
                        src.message(to, a.XdndLeave, [0; 4])?;
                        src.message(to, a.XdndEnter, [to.version << 24, a.UriList, 0, 0])?;
                        src.message(to, a.XdndPosition, [0, xy, CURRENT_TIME, a.XdndActionCopy])?;
                        released_to = Some((to, xy));
                        recheck = Some(Instant::now() + Duration::from_millis(80));
                        deadline = Instant::now() + Duration::from_secs(2);
                    } else {
                        src.message(to, a.XdndLeave, [0; 4])?;
                        return Ok(Outcome::Cancelled);
                    }
                } else if !down {
                    return Ok(Outcome::Cancelled);
                }
                position = Some(xy);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    if let Some((to, _)) = released_to.filter(|_| !dropped) {
        src.message(to, a.XdndLeave, [0; 4])?;
        return Ok(Outcome::Cancelled);
    }
    Ok(Outcome::Failed)
}
