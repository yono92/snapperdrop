pub mod capture;
pub mod core;
pub mod desktop;
#[cfg(all(windows, target_arch = "x86_64"))]
pub mod update;

use crate::{
    domain::{region::Bounds, Code, Outcome},
    platform,
    storage::cleanup,
};
use std::{
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

use self::core::Library;

pub struct Backend {
    board: Mutex<Library>,
    pub root: PathBuf,
    selection: Mutex<Option<capture::Session>>,
    stopping: AtomicBool,
}

impl Backend {
    pub fn prepare(root: PathBuf) -> Result<Self, Code> {
        let board = core::library(&root)?;
        Ok(Self {
            board: Mutex::new(board), root, selection: Mutex::new(None),
            stopping: AtomicBool::new(false),
        })
    }

    pub fn lock(&self) -> Result<MutexGuard<'_, Library>, Code> {
        self.board.lock().map_err(|_| Code::StorageFailed)
    }

    pub fn seal(&self) {
        if self.stopping.swap(true, Ordering::AcqRel) { return; }
        let now = Instant::now();
        let Ok(retired) = self.lock().map(|mut b| b.close(now)) else { return; };
        core::release(&self.root, retired, now);
    }
}

pub fn changed(app: &AppHandle, seq: u64) {
    let _ = app.emit_to("card", "state-changed", serde_json::json!({ "seq": seq }));
}

pub fn finish(app: &AppHandle, id: u64, outcome: Outcome) {
    let state = app.state::<Backend>();
    let Ok(result) = state.lock().map(|mut b| b.finish_drag(id, outcome, Instant::now())) else { return; };
    if let Some(seq) = result {
        let _ = app.emit_to("card", "drag-finished", serde_json::json!({
            "seq": seq, "attemptId": id, "outcome": outcome,
        }));
        changed(app,seq);
    }
}

pub fn card(app: &AppHandle) -> Result<WebviewWindow, Code> {
    app.get_webview_window("card").ok_or(Code::WindowFailed)
}

fn place(card: &WebviewWindow, avoid: Option<Bounds>) -> tauri::Result<()> {
    if platform::capture::wayland() { return Ok(()); }
    let p = card.cursor_position()?;
    let Some(m) = card.monitor_from_point(p.x, p.y)? else { return Ok(()); };
    let work = m.work_area();
    let bounds = Bounds {
        x: work.position.x, y: work.position.y, width: work.size.width, height: work.size.height,
    };
    let size = card.outer_size()?;
    let ratio = m.scale_factor() / card.scale_factor()?;
    let target = ((size.width as f64 * ratio).ceil() as u32, (size.height as f64 * ratio).ceil() as u32);
    let point = (p.x as i32, p.y as i32);
    let gap = (12. * m.scale_factor()) as i32;
    let (x, y) = match avoid {
        Some(photo) => bounds.beside(point, target, gap, photo),
        None => bounds.near(point, target, gap),
    };
    card.set_position(PhysicalPosition::new(x,y))
}

pub fn reveal(app: &AppHandle, position: bool, avoid: Option<Bounds>) -> Result<(), Code> {
    let card = card(app)?;
    if card.is_minimized().unwrap_or(false) { let _ = card.unminimize(); }
    if position { let _ = place(&card, avoid); }
    card.show().map_err(|_| Code::WindowFailed)?;
    let _ = card.set_focus();
    Ok(())
}

pub fn recent(app: &AppHandle, id: Option<&str>) -> Result<(), Code> {
    let state = app.state::<Backend>();
    let seq = state.lock()?.show_recent(id, Instant::now())?;
    changed(app, seq);
    let _ = app.emit_to("card", "recent-opened", ());
    reveal(app, id.is_none(), None)
}

pub fn maintain(app: AppHandle) {
    std::thread::spawn(move || {
        let mut next_sweep = Instant::now() + Duration::from_secs(20);
        let mut held: Vec<cleanup::Retained> = vec![];
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let state = app.state::<Backend>();
            if state.stopping.load(Ordering::Acquire) { return; }
            let now = Instant::now();
            let Ok((seq, retired)) = state.lock().map(|mut board| {
                (board.expire(now), board.take_retired(now))
            }) else { return; };
            if let Some(seq) = seq { changed(&app, seq); }
            for (data, holds) in retired {
                if let Some(retention) = data.release(&holds, now) { held.push(retention); }
            }
            held.retain_mut(|p| p.pending(now));
            if now >= next_sweep {
                cleanup::sweep(&state.root);
                next_sweep = now + Duration::from_secs(20);
            }
        }
    });
}
