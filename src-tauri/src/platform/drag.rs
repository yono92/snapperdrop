use crate::{app::{finish, Backend}, domain::Outcome};
use drag::{DragItem, DragMode, DragResult, Image, Options};
use std::path::PathBuf;
use tauri::{Manager, WebviewWindow};

// Windows에서는 호출 안에서 콜백이 올 수 있고 GTK에서는 호출 뒤에 올 수 있다.
pub fn begin(card: WebviewWindow, id: u64, paths: Vec<PathBuf>, image: Vec<u8>) {
    let app = card.app_handle().clone();
    let state = app.state::<Backend>();
    if !state.lock().is_ok_and(|mut board| board.activate_drag(id)) { return; }

    #[cfg(target_os = "linux")]
    let Ok(window) = card.gtk_window() else {
        finish(&app, id, Outcome::Failed);
        return;
    };
    #[cfg(not(target_os = "linux"))]
    let window = card;

    let callback_app = app.clone();
    let result = drag::start_drag(
        &window,
        DragItem::Files(paths),
        Image::Raw(image),
        move |result, _| {
            let outcome = match result {
                DragResult::Dropped => Outcome::Dropped,
                DragResult::Cancel => Outcome::Cancelled,
            };
            finish(&callback_app,id,outcome);
        },
        Options { mode: DragMode::Copy, ..Default::default() },
    );
    // Windows 버전의 start_drag는 동기 함수다. 창 핸들을 얻지 못하면
    // 콜백 없이 Ok를 돌려줄 수 있다. 이미 끝난 시도는 finish가 무시한다.
    if cfg!(windows) || result.is_err() { finish(&app, id, Outcome::Failed); }
}
