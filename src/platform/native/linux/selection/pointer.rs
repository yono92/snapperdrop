//! Observe the current pointer independently of the speed of XGetImage.
//! Keep only the latest in-bounds state and ripple. No input subscriptions.
use super::*;
use crate::storage::video::{
    effects::{Focus, Overlay, Pointer},
    Session,
};
use std::{
    sync::{mpsc, Arc, Mutex},
    thread::{Builder, Scope},
    time::Duration,
};

#[derive(Default)]
struct Sample {
    epoch: Option<u64>,
    pointer: Option<Pointer>,
    overlay: Overlay,
}

pub(super) struct Sampler {
    sample: Arc<Mutex<Sample>>,
    _stop: mpsc::Sender<()>,
}

impl Sampler {
    pub(super) fn start<'scope, 'env>(
        scope: &'scope Scope<'scope, 'env>,
        session: &'scope Session,
        root: Window,
        source: Window,
        bounds: Rectangle,
    ) -> Result<Option<Self>, Code> {
        if !session.options.clicks && !session.options.cursor && !session.options.navigation {
            return Ok(None);
        }
        let (conn, _) = x11rb::connect(None).map_err(unavailable)?;
        let sample = Arc::new(Mutex::new(Sample::default()));
        let shared = sample.clone();
        let (tx, rx) = mpsc::channel();
        let delay = Duration::from_millis(if session.options.clicks { 8 } else { 16 });
        Builder::new()
            .name("recording-pointer".into())
            .spawn_scoped(scope, move || {
                while let Err(mpsc::RecvTimeoutError::Timeout) = rx.recv_timeout(delay) {
                    let epoch = session.live_epoch();
                    let pointer = epoch
                        .filter(|_| session.options.clicks || session.options.cursor)
                        .and_then(|_| read_pointer(&conn, root, source, bounds));
                    let mut state = shared.lock().unwrap();
                    if epoch.is_none() || epoch != session.live_epoch() {
                        *state = Sample::default();
                        continue;
                    }
                    if state.epoch != epoch {
                        state.overlay = Overlay::default();
                        state.epoch = epoch;
                    }
                    state.pointer = pointer;
                    if session.options.clicks {
                        state.overlay.sample_buttons(pointer, session.elapsed());
                    }
                }
            })
            .map_err(|_| Code::CaptureFailed)?;
        Ok(Some(Self { sample, _stop: tx }))
    }

    pub(super) fn draw(&self, session: &Session, frame: &mut RgbaImage, focus: Option<Focus>) {
        let mut state = self.sample.lock().unwrap();
        if state.epoch.is_some() && state.epoch == session.live_epoch() {
            let pointer = state.pointer;
            state
                .overlay
                .draw(frame, &session.options, session.elapsed(), pointer, focus);
        }
    }
}

fn read_pointer(conn: &RustConnection, root: Window, source: Window, bounds: Rectangle) -> Option<Pointer> {
    let p = conn.query_pointer(source).ok()?.reply().ok()?;
    if !p.same_screen || (source != root && conn.query_pointer(root).ok()?.reply().ok()?.child != source) {
        return None;
    }
    let x = i32::from(p.win_x) - i32::from(bounds.x);
    let y = i32::from(p.win_y) - i32::from(bounds.y);
    if !(0..i32::from(bounds.width)).contains(&x) || !(0..i32::from(bounds.height)).contains(&y) {
        return None;
    }
    Some(Pointer {
        x,
        y,
        left: p.mask.contains(KeyButMask::BUTTON1),
        right: p.mask.contains(KeyButMask::BUTTON3),
    })
}
