//! Share winit's display and pointer grab. A second Wayland connection cannot
//! start a drag for a surface on the first connection.
use super::{oneshot, uri_list, window, Outcome, Transfer};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle};
use std::{
    cell::RefCell,
    io::Write,
    time::{Duration, Instant},
};
use wayland_client::{
    backend::{Backend, ObjectId},
    delegate_noop, event_created_child,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_data_device, wl_data_device_manager, wl_data_offer, wl_data_source, wl_pointer, wl_registry,
        wl_seat, wl_surface::WlSurface,
    },
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};

const URI: &str = "text/uri-list";
thread_local! {
    static CARD: RefCell<Option<Card>> = const { RefCell::new(None) };
}

struct Drag {
    source: wl_data_source::WlDataSource,
    content: Vec<u8>,
    finish: oneshot::Sender<Outcome>,
    started: Instant,
    sent: bool,
}

#[derive(Default)]
struct State {
    pointer: Option<wl_pointer::WlPointer>,
    incoming: Option<wl_data_offer::WlDataOffer>,
    serial: Option<u32>,
    drag: Option<Drag>,
}

impl State {
    fn complete(&mut self, outcome: Outcome) {
        if let Some(drag) = self.drag.take() {
            drag.source.destroy();
            let _ = drag.finish.send(outcome);
        }
    }
}

struct Card {
    queue: EventQueue<State>,
    state: State,
    manager: wl_data_device_manager::WlDataDeviceManager,
    seat: wl_seat::WlSeat,
    device: wl_data_device::WlDataDevice,
    conn: Connection,
}

impl Card {
    fn new(window: &dyn window::Window) -> Option<Self> {
        let RawDisplayHandle::Wayland(display) = window.display_handle().ok()?.as_raw() else { return None };
        // SAFETY: only on winit's event thread. The guest never owns or disconnects the
        // display. detach runs before closing the sole card or exiting the event loop.
        let conn = Connection::from_backend(unsafe {
            Backend::from_foreign_display(display.display.as_ptr().cast())
        });
        let (globals, mut queue) = registry_queue_init::<State>(&conn).ok()?;
        let qh = queue.handle();
        let seat = globals.bind::<wl_seat::WlSeat, _, _>(&qh, 5..=5, ()).ok()?;
        let manager =
            globals.bind::<wl_data_device_manager::WlDataDeviceManager, _, _>(&qh, 3..=3, ()).ok()?;
        let device = manager.get_data_device(&seat, &qh, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).ok()?;
        conn.flush().ok()?;
        Some(Self { queue, state, manager, seat, device, conn })
    }

    fn surface(&self, window: &dyn window::Window) -> Option<WlSurface> {
        let RawWindowHandle::Wayland(handle) = window.window_handle().ok()?.as_raw() else { return None };
        // SAFETY: this is the wl_surface from window::run. It is used only for
        // start_drag during the callback, never retained by the card.
        let id =
            unsafe { ObjectId::from_ptr(WlSurface::interface(), handle.surface.as_ptr().cast()) }.ok()?;
        WlSurface::from_id(&self.conn, id).ok()
    }

    fn dispatch(&mut self) {
        if self.queue.dispatch_pending(&mut self.state).is_err()
            || self.state.drag.as_ref().is_some_and(|d| d.started.elapsed() > Duration::from_secs(120))
        {
            self.state.complete(Outcome::Failed);
        }
        let _ = self.conn.flush();
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        self.state.complete(Outcome::Cancelled);
        if let Some(offer) = self.state.incoming.take() {
            offer.destroy();
        }
        if let Some(pointer) = self.state.pointer.take() {
            pointer.release();
        }
        self.device.release();
        self.seat.release();
        let _ = self.conn.flush();
    }
}

pub(super) fn attach(window: &dyn window::Window) {
    CARD.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Card::new(window);
        }
    });
}

pub(crate) fn detach() {
    CARD.with_borrow_mut(|slot| *slot = None);
}
pub(crate) fn dispatch() {
    CARD.with_borrow_mut(|slot| {
        if let Some(card) = slot {
            card.dispatch();
        }
    });
}

pub(super) fn begin(window: &dyn window::Window, transfer: Transfer, tx: oneshot::Sender<Outcome>) {
    CARD.with_borrow_mut(|slot| {
        let Some(card) = slot else {
            return;
        };
        card.dispatch();
        let Some(origin) = card.surface(window) else {
            return;
        };
        let Some(serial) = card.state.serial.take() else {
            let _ = tx.send(Outcome::Cancelled);
            return;
        };
        let Ok((paths, _)) = transfer.delivery() else {
            return;
        };
        let source = card.manager.create_data_source(&card.queue.handle(), ());
        source.offer(URI.to_owned());
        source.set_actions(wl_data_device_manager::DndAction::Copy);
        card.device.start_drag(Some(&source), &origin, None, serial);
        card.state.drag = Some(Drag {
            source,
            content: uri_list(&paths),
            finish: tx,
            started: Instant::now(),
            sent: false,
        });
        if card.conn.flush().is_err() {
            card.state.complete(Outcome::Failed);
        }
    });
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(caps) } = event {
            if caps.contains(wl_seat::Capability::Pointer) {
                if state.pointer.is_none() {
                    state.pointer = Some(seat.get_pointer(qh, ()));
                }
            } else if let Some(pointer) = state.pointer.take() {
                pointer.release();
                state.serial = None;
                state.complete(Outcome::Cancelled);
            }
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Button { serial, button: 0x110, state: pressed, .. } => {
                state.serial = (pressed == WEnum::Value(wl_pointer::ButtonState::Pressed)).then_some(serial);
            }
            wl_pointer::Event::Leave { .. } => state.serial = None,
            _ => {}
        }
    }
}

impl Dispatch<wl_data_source::WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        source: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(drag) = state.drag.as_mut().filter(|d| d.source == *source) else {
            return;
        };
        match event {
            wl_data_source::Event::Send { mime_type, fd } if mime_type == URI => {
                drag.sent |= std::fs::File::from(fd).write_all(&drag.content).is_ok();
            }
            wl_data_source::Event::Cancelled => state.complete(Outcome::Cancelled),
            wl_data_source::Event::DndFinished => {
                let result = if drag.sent { Outcome::Dropped } else { Outcome::Failed };
                state.complete(result);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Destroying the offer at Enter can cancel the entire drag while it
        // is still crossing our card. Reject self-drops and release at Leave.
        match event {
            wl_data_device::Event::Enter { serial, id: Some(offer), .. } => {
                offer.accept(serial, None);
                if let Some(old) = state.incoming.replace(offer) {
                    old.destroy();
                }
            }
            wl_data_device::Event::Leave | wl_data_device::Event::Drop => {
                if let Some(offer) = state.incoming.take() {
                    offer.destroy();
                }
            }
            wl_data_device::Event::Selection { id: Some(offer) } => offer.destroy(),
            _ => {}
        }
    }
    event_created_child!(State, wl_data_device::WlDataDevice, [wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ())]);
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for State {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(State: ignore wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(State: ignore wl_data_offer::WlDataOffer);
