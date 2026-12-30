use super::{card, changed, reveal, Backend};
use crate::{
    domain::{region::{Bounds, Rect}, Capture, Code},
    platform::capture::{self, Screen},
    storage::Store,
};
use image::RgbaImage;
use std::{
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
};

const SELECTION_TIMEOUT: Duration = Duration::from_secs(90);
type Answer = Result<(usize, Rect), Code>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_window_created_for_this_request_can_complete_it_once() {
        let (sender, receiver) = mpsc::channel();
        let mut pending = Some(Session { id: 11, count: 2, sender });
        for (label, id) in [
            ("card", 11), ("selection-10-1", 11), ("selection-11-2", 11),
            ("selection-11-1", 10), ("selection-11-1extra", 11),
        ] {
            assert!(respond(&mut pending, label, id, None).is_err());
        }
        let rect = Rect { x1: 0., x2: 12., y1: 0., y2: 34. };
        assert!(respond(&mut pending, "selection-11-1", 11, Some(rect)).is_ok());
        assert!(respond(&mut pending, "selection-11-0", 11, None).is_err());
        let (index, submitted) = receiver.try_recv().unwrap().unwrap();
        assert_eq!((index, submitted.y2), (1, 34.));
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn cancellation_has_no_rectangle() {
        let (sender, receiver) = mpsc::channel();
        let mut pending = Some(Session { id: 7, count: 1, sender });
        respond(&mut pending, "selection-7-0", 7, None).unwrap();
        assert_eq!(receiver.try_recv().unwrap().unwrap_err(), Code::Cancelled);
        assert!(pending.is_none());
    }
}

pub struct Session {
    id: u64,
    count: usize,
    sender: mpsc::Sender<Answer>,
}

fn label(id: u64, i: usize) -> String {
    format!("selection-{id}-{i}")
}

fn respond(slot: &mut Option<Session>, source: &str, id: u64, rect: Option<Rect>) -> Result<(), Code> {
    let session = slot.as_ref().filter(|s| s.id == id).ok_or(Code::StaleJob)?;
    let index = (0..session.count).find(|i| source == label(id, *i)).ok_or(Code::Forbidden)?;
    let sender = slot.take().ok_or(Code::StaleJob)?.sender;
    sender.send(rect.map(|r| (index, r)).ok_or(Code::Cancelled)).map_err(|_| Code::StaleJob)
}

pub fn answer(state: &Backend, source: &str, id: u64, rect: Option<Rect>) -> Result<(), Code> {
    let mut slot = state.selection.lock().map_err(|_| Code::WindowFailed)?;
    respond(&mut slot, source, id, rect)
}

struct Overlays(Vec<WebviewWindow>);

impl Overlays {
    fn create(&mut self, app: &AppHandle, id: u64, index: usize, screen: Screen) -> Result<(), Code> {
        let name = label(id, index);
        let builder = WebviewWindowBuilder::new(app, &name, WebviewUrl::App("index.html".into()))
            .title("SnapperDrop · 영역 선택")
            .visible(false)
            .focused(false)
            .transparent(true)
            .decorations(false)
            .shadow(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .browser_accelerator_keys(false)
            .resizable(false)
            .accept_first_mouse(true)
            .on_navigation(crate::platform::window::local_page)
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny)
            .disable_drag_drop_handler();
        // 정수로 반올림된 CSS 창 크기 대신 실제 픽셀 경계를 쓴다. IPC에는 좌표만 받는다.
        let [width, height, nx, ny] = screen.grid();
        let scale = screen.scale;
        let builder = builder.initialization_script(format!(
            "Object.defineProperty(window, '__SNAPPER_DISPLAY__', {{ value: Object.freeze({{ grid: Object.freeze([{width},{height},{nx},{ny}]), scale: {scale} }}) }});"
        ));
        #[cfg(windows)]
        let builder = builder.no_redirection_bitmap(true).content_protected(true);
        let window = builder.build().map_err(|_| Code::WindowFailed)?;
        self.0.push(window.clone());
        let handle = app.clone();
        window.on_window_event(move |event| {
            match event {
                WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
                WindowEvent::Destroyed => (),
                _ => return,
            }
            if let Some(backend) = handle.try_state::<Backend>() {
                let _ = answer(&backend, &name, id, None);
            }
        });
        let b = screen.bounds;
        let origin = PhysicalPosition::new(b.x, b.y);
        window.set_position(origin).map_err(|_| Code::WindowFailed)?;
        window.set_size(PhysicalSize::new(b.width, b.height)).map_err(|_| Code::WindowFailed)?;
        // 화면 배율 변경 시 창 관리자가 위치를 다시 조정할 수 있다.
        window.set_position(origin).map_err(|_| Code::WindowFailed)?;
        Ok(())
    }

    fn show(&self, screens: &[Screen], card: &WebviewWindow) -> Result<(), Code> {
        let cursor = card.cursor_position().ok();
        let mut focus = 0;
        for (i, (window, screen)) in self.0.iter().zip(screens).enumerate() {
            window.show().map_err(|_| Code::WindowFailed)?;
            screen.check_window(window)?;
            let b = screen.bounds;
            if cursor.is_some_and(|p| {
                (0.0..f64::from(b.width)).contains(&(p.x - f64::from(b.x)))
                    && (0.0..f64::from(b.height)).contains(&(p.y - f64::from(b.y)))
            }) {
                focus = i;
            }
        }
        self.0.get(focus).ok_or(Code::AreaUnavailable)?.set_focus().map_err(|_| Code::WindowFailed)
    }
}

impl Drop for Overlays {
    fn drop(&mut self) {
        for overlay in self.0.drain(..) {
            let _ = overlay.hide();
            let _ = overlay.destroy();
        }
    }
}

fn hidden(window: &WebviewWindow) -> Result<(), Code> {
    match window.is_visible() {
        Ok(false) => Ok(()),
        _ => Err(Code::WindowFailed),
    }
}

fn select(app: &AppHandle, card: &WebviewWindow, id: u64) -> Result<(RgbaImage, Option<Bounds>), Code> {
    let screens = capture::screens(card)?;
    let state = app.state::<Backend>();
    let mut overlays = Overlays(vec![]);
    for (i, screen) in screens.iter().enumerate() {
        overlays.create(app, id, i, *screen)?;
    }
    let (sender, receiver) = mpsc::channel();
    {
        let mut slot = state.selection.lock().map_err(|_| Code::WindowFailed)?;
        if slot.is_some() { return Err(Code::Busy); }
        *slot = Some(Session { id, count: screens.len(), sender });
    }
    let selection = overlays.show(&screens, card).and_then(|_| {
        receiver.recv_timeout(SELECTION_TIMEOUT).map_err(|_| Code::Cancelled)?
    });
    // 성공, 타임아웃, 창 생성 실패 모두 동일한 경로로 요청을 비운다.
    let _ = state.selection.lock().map_err(|_| Code::WindowFailed)?.take();
    let (i, rect) = selection?;
    let screen = screens.get(i).ok_or(Code::DisplayChanged)?;
    screen.check_window(&overlays.0[i])?;
    let pixels = screen.pixels(rect)?;
    for overlay in &overlays.0 {
        overlay.hide().map_err(|_| Code::WindowFailed)?;
        hidden(overlay)?;
    }
    drop(overlays);
    capture::wait_for_hide()?;
    hidden(card)?;
    if capture::screens(card)? != screens { return Err(Code::DisplayChanged); }
    if !state.lock()?.selecting(id) { return Err(Code::StaleJob); }
    Ok((screen.read(pixels)?, Some(screen.bounds.absolute(pixels))))
}

fn photograph(app: &AppHandle, id: u64) -> Result<(u64, Option<Bounds>), Code> {
    let window = card(app)?;
    window.hide().map_err(|_| Code::WindowFailed)?;
    hidden(&window)?;
    capture::permission()?;
    #[cfg(target_os = "linux")]
    let (image, avoid) = if capture::wayland() {
        capture::wait_for_hide()?;
        (crate::platform::portal::area()?, None)
    } else {
        select(app, &window, id)?
    };
    #[cfg(not(target_os = "linux"))]
    let (image, avoid) = select(app, &window, id)?;
    let size = image.dimensions();
    let state = app.state::<Backend>();
    let parent = state.lock()?.prepare_capture(id, Instant::now())?;
    let files = Arc::new(Store::captured(&state.root, parent.as_deref(), image)?);
    let result = state.lock().and_then(|mut board| {
        board.commit_capture(id, files.clone(), size, Instant::now())
    });
    if result.is_err() { let _ = files.release(&[], Instant::now()); }
    result.map(|seq| (seq, avoid))
}

fn complete(app: &AppHandle, id: u64, result: Result<(u64, Option<Bounds>), Code>) {
    let (seq, outcome, code, avoid) = match result {
        Ok((seq, avoid)) => (seq, "captured", None, avoid),
        Err(code) => {
            let state = app.state::<Backend>();
            let Some(seq) = state.lock().ok().and_then(|mut b| b.abort(id)) else { return; };
            if code == Code::Cancelled {
                (seq, "cancelled", None, None)
            } else {
                (seq, "failed", Some(code), None)
            }
        }
    };
    let _ = app.emit_to("card", "capture-finished", serde_json::json!({
        "requestId": id, "seq": seq, "outcome": outcome, "code": code,
    }));
    changed(app, seq);
    let _ = reveal(app, result.is_ok(), avoid);
}

pub fn begin(app: &AppHandle, mode: Capture) -> Result<u64, Code> {
    let state = app.state::<Backend>();
    let id = state.lock()?.begin_capture(mode, Instant::now())?;
    changed(app, id);
    // Windows에서 동기 IPC 처리 중 WebView를 만들면 주 스레드가 멈출 수 있다.
    let handle = app.clone();
    if std::thread::Builder::new().name("capture".into()).spawn(move || {
        let result = photograph(&handle, id);
        complete(&handle, id, result);
    }).is_err() {
        complete(app, id, Err(Code::WindowFailed));
        return Err(Code::WindowFailed);
    }
    Ok(id)
}
