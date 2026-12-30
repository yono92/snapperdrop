use crate::{
    app::{self, Backend},
    domain::{
        composition::Draft,
        launch::{Action, Status},
        region::Rect, Capture, Code, Outcome, Selection, Snapshot,
    },
    platform,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{sync::Arc, time::Instant};
use tauri::{
    ipc::{InvokeBody, Request, Response},
    AppHandle, Manager, State, WebviewWindow,
};
use tauri_plugin_clipboard_manager::ClipboardExt;

#[derive(Serialize, Debug)]
pub struct Error { code: Code }

impl From<Code> for Error {
    fn from(code: Code) -> Self { Self { code } }
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Thumbnail { job_id: String, photo_id: String }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Target { job_id: String, revision: u32, photo_id: String }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct History { job_id: Option<String> }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Forget { job_id: String, revision: u32 }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Restore { job_id: String, revision: u32, confirm_reveal: bool }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct ShortcutChoice { action: Action }

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Region { request_id: u64, rect: Rect }

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Ticket { request_id: u64 }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Accepted { attempt_id: u64 }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn composition_accepts_only_local_card_instructions() {
        let body = json!({"jobId":"j3","revision":1,"layout":"vertical","photoIds":["a","b"],"marks":[]});
        assert!(decode::<Draft>("card",&InvokeBody::Json(body.clone())).is_ok());
        assert!(decode::<Draft>("selection-1",&InvokeBody::Json(body.clone())).is_err());
        for field in ["file","path","width","image","url"] {
            let mut bad = body.clone();
            bad[field] = json!("x");
            assert!(parse::<Draft>(&InvokeBody::Json(bad)).is_err());
        }
        let mut bad = body;
        bad["marks"] = json!([{"kind":"mask","x1":0,"y1":0,"x2":8,"y2":8,"opacity":0.1}]);
        assert!(parse::<Draft>(&InvokeBody::Json(bad)).is_err());
        let no_consent = InvokeBody::Json(json!({"jobId":"j3","revision":2}));
        assert!(decode::<Restore>("card",&no_consent).is_err());
    }

    #[test]
    fn reject_foreign_window_unexpected_keys_paths_and_raw_data() {
        let payload = InvokeBody::Json(json!({"jobId":"a","photoId":"b"}));
        assert!(decode::<Thumbnail>("card",&payload).is_ok());
        assert_eq!(decode::<Thumbnail>("selection-1",&payload).unwrap_err().code,Code::Forbidden);
        for body in [
            InvokeBody::Json(json!({"path":"outside"})),
            InvokeBody::Json(json!({"jobId":"a","photoId":"b","uri":"file:"})),
            InvokeBody::Json(json!([])),
            InvokeBody::Raw(vec![1]),
        ] {
            assert!(decode::<Empty>("card",&body).is_err());
            assert!(decode::<Thumbnail>("card",&body).is_err());
        }
    }

    #[test]
    fn privileged_commands_do_not_accept_supplied_paths_or_scale() {
        for body in [
            json!({"mode":"new","path":"a.png"}),
            json!({"mode":"append","jobId":"j2","revision":1,"uri":"outside"}),
            json!({"mode":"new","jobId":"j2"}),
            json!({"jobId":"j2","revision":1,"photoId":"p2","path":"a.png"}),
            json!({"requestId":7,"rect":{"x1":0,"y1":0,"x2":4,"y2":4,"scale":2}}),
        ] {
            let body = InvokeBody::Json(body);
            assert!(parse::<Capture>(&body).is_err());
            assert!(parse::<Target>(&body).is_err());
            assert!(parse::<Region>(&body).is_err());
        }
        assert!(parse::<Region>(&InvokeBody::Json(json!({
            "requestId":7,"rect":{"x1":0,"y1":0,"x2":4,"y2":4}
        }))).is_ok());
    }
}

fn parse<T: DeserializeOwned>(body: &InvokeBody) -> Result<T,Error> {
    match body {
        InvokeBody::Json(value) if value.is_object() =>
            serde_json::from_value(value.clone()).map_err(|_| Code::InvalidSelection.into()),
        _ => Err(Code::InvalidSelection.into()),
    }
}

fn decode<T: DeserializeOwned>(label: &str, body: &InvokeBody) -> Result<T,Error> {
    if label != "card" { return Err(Code::Forbidden.into()); }
    parse(body)
}

#[tauri::command]
pub fn get_snapshot(window: WebviewWindow, request: Request<'_>, state: State<'_,Backend>)
    -> Result<Snapshot,Error> {
    decode::<Empty>(window.label(),request.body())?;
    Ok(state.lock()?.snapshot(Instant::now()))
}

#[tauri::command]
pub fn read_thumbnail(window: WebviewWindow, request: Request<'_>, state: State<'_,Backend>)
    -> Result<Response,Error> {
    let args: Thumbnail = decode(window.label(),request.body())?;
    let (files, index) = state.lock()?.thumbnail(&args.job_id,&args.photo_id,Instant::now())?;
    Ok(Response::new(files.thumbnail(index)?))
}

#[tauri::command]
pub fn hide_card(window: WebviewWindow, request: Request<'_>, state: State<'_,Backend>)
    -> Result<(),Error> {
    decode::<Empty>(window.label(),request.body())?;
    state.lock()?.idle()?;
    app::desktop::hide(&window)?;
    Ok(())
}

#[tauri::command]
pub fn card_ready(window: WebviewWindow, request: Request<'_>) -> Result<(), Error> {
    decode::<Empty>(window.label(), request.body())?;
    app::desktop::ready(window.app_handle())?;
    Ok(())
}

#[tauri::command]
pub fn desktop_status(window: WebviewWindow, request: Request<'_>) -> Result<Status, Error> {
    decode::<Empty>(window.label(), request.body())?;
    Ok(window.state::<app::desktop::Desktop>().status()?)
}

#[tauri::command]
pub async fn try_shortcut(window: WebviewWindow, request: Request<'_>) -> Result<(), Error> {
    let choice: ShortcutChoice = decode(window.label(), request.body())?;
    app::desktop::alternative(window.app_handle(), choice.action)?;
    Ok(())
}

#[tauri::command]
pub fn quit_app(window: WebviewWindow, request: Request<'_>) -> Result<(), Error> {
    decode::<Empty>(window.label(), request.body())?;
    app::desktop::quit(window.app_handle())?;
    Ok(())
}

#[tauri::command]
pub fn begin_capture(window: WebviewWindow, request: Request<'_>) -> Result<Ticket,Error> {
    let mode: Capture = decode(window.label(), request.body())?;
    let request_id = app::capture::begin(window.app_handle(), mode)?;
    Ok(Ticket { request_id })
}

#[tauri::command]
pub fn submit_region(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(), Error> {
    let args: Region = parse(request.body())?;
    app::capture::answer(&state, window.label(), args.request_id, Some(args.rect))?;
    Ok(())
}

#[tauri::command]
pub fn cancel_region(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(), Error> {
    let args: Ticket = parse(request.body())?;
    app::capture::answer(&state, window.label(), args.request_id, None)?;
    Ok(())
}

#[tauri::command]
pub fn show_recent(window: WebviewWindow, request: Request<'_>) -> Result<(), Error> {
    let args: History = decode(window.label(), request.body())?;
    app::recent(window.app_handle(), args.job_id.as_deref())?;
    Ok(())
}

#[tauri::command]
pub fn forget_job(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(), Error> {
    let args: Forget = decode(window.label(), request.body())?;
    let seq = state.lock()?.forget(&args.job_id, args.revision, Instant::now())?;
    app::changed(window.app_handle(), seq);
    Ok(())
}

fn release(app: &AppHandle, state: &Backend, id: u64) {
    if let Some(seq) = state.lock().ok().and_then(|mut board| board.abort(id)) {
        app::changed(app, seq);
    }
}

#[tauri::command]
pub async fn copy_photo(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(), Error> {
    let a: Target = decode(window.label(), request.body())?;
    let (id, files, index) = state.lock()?.copy(&a.job_id, a.revision, &a.photo_id, Instant::now())?;
    let app = window.app_handle().clone();
    app::changed(&app, id);
    let clipboard = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let pixels = files.original(index)?;
        let (w, h) = pixels.dimensions();
        let image = tauri::image::Image::new_owned(pixels.into_raw(), w, h);
        clipboard.clipboard().write_image(&image).map_err(|_| Code::ClipboardFailed)
    }).await.unwrap_or(Err(Code::ClipboardFailed));
    release(&app, &state, id);
    Ok(result?)
}

#[tauri::command]
pub async fn compose_photo(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(),Error> {
    let draft: Draft = decode(window.label(),request.body())?;
    let (ticket,store,plan) = state.lock()?.compose(draft,Instant::now())?;
    let app = window.app_handle();
    app::changed(app,ticket);
    let root = state.root.clone();
    let result = tauri::async_runtime::spawn_blocking(move || store.composed(&root,&plan))
        .await.unwrap_or(Err(Code::StorageFailed)).and_then(|store| {
            let files = Arc::new(store);
            let now = Instant::now();
            let commit = state.lock().and_then(|mut book| book.commit_composition(ticket,files.clone(),now));
            if commit.is_err() { let _ = files.release(&[],now); }
            commit
        });
    match result {
        Ok(seq) => { app::changed(app,seq); Ok(()) }
        Err(code) => { release(app,&state,ticket); Err(code.into()) }
    }
}

#[tauri::command]
pub fn restore_photos(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(),Error> {
    let args: Restore = decode(window.label(),request.body())?;
    if !args.confirm_reveal { return Err(Code::InvalidSelection.into()); }
    let seq = state.lock()?.restore_source(&args.job_id,args.revision,Instant::now())?;
    app::changed(window.app_handle(),seq);
    Ok(())
}

#[tauri::command]
pub async fn remove_photo(window: WebviewWindow, request: Request<'_>, state: State<'_, Backend>)
    -> Result<(), Error> {
    let a: Target = decode(window.label(), request.body())?;
    let (id, files, index) = state.lock()?.edit(&a.job_id, a.revision, &a.photo_id, Instant::now())?;
    let app = window.app_handle();
    app::changed(app, id);
    let root = state.root.clone();
    let updated = tauri::async_runtime::spawn_blocking(move || files.without(&root, index))
        .await.unwrap_or(Err(Code::StorageFailed));
    let result = updated.and_then(|files| {
        let files = files.map(Arc::new);
        let committed = state.lock().and_then(|mut board| {
            board.commit_edit(id, files.clone(), Instant::now())
        });
        if committed.is_err() {
            if let Some(files) = files { let _ = files.release(&[], Instant::now()); }
        }
        committed
    });
    match result {
        Ok(seq) => { app::changed(app, seq); Ok(()) }
        Err(code) => { release(app, &state, id); Err(code.into()) }
    }
}

#[tauri::command]
pub async fn start_drag(window: WebviewWindow, request: Request<'_>, state: State<'_,Backend>)
    -> Result<Accepted,Error> {
    let selection: Selection = decode(window.label(),request.body())?;
    let transfer = app::core::Transfer::reserve(&mut *state.lock()?, selection, Instant::now())?;
    let id = transfer.id;
    let app = window.app_handle().clone();
    let (paths, thumb) = match transfer.delivery() {
        Ok(data) => data,
        Err(code) => {
            app::finish(&app, id, Outcome::Failed);
            return Err(code.into());
        }
    };
    app::changed(&app, id);
    if app.run_on_main_thread(move || platform::drag::begin(window,id,paths,thumb)).is_err() {
        app::finish(&app,id,Outcome::Failed);
    }
    Ok(Accepted { attempt_id: id })
}

#[cfg(all(windows, target_arch = "x86_64"))]
use crate::domain::update::{Fault, Snapshot as UpdateStatus};

#[cfg(all(windows, target_arch = "x86_64"))]
#[derive(Debug, Serialize)]
pub struct UpdateFailure { code: Fault }

#[cfg(all(windows, target_arch = "x86_64"))]
impl From<Fault> for UpdateFailure {
    fn from(code: Fault) -> Self { Self { code } }
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Toggle { enabled: bool }

#[cfg(all(windows, target_arch = "x86_64"))]
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Attempt { attempt_id: String }

#[cfg(all(windows, target_arch = "x86_64"))]
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Approval { attempt_id: String, confirm_restart: bool }

#[cfg(all(windows, target_arch = "x86_64"))]
fn update_input<T: DeserializeOwned>(label: &str, body: &InvokeBody) -> Result<T, UpdateFailure> {
    if label != "card" { return Err(Fault::Forbidden.into()); }
    parse(body).map_err(|_| Fault::InvalidRequest.into())
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub fn get_update_status(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    update_input::<Empty>(window.label(), request.body())?;
    Ok(app::update::status(window.app_handle())?)
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub fn check_update(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    update_input::<Empty>(window.label(), request.body())?;
    Ok(app::update::check(window.app_handle())?)
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub async fn set_update_checks(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    let args: Toggle = update_input(window.label(), request.body())?;
    Ok(app::update::set_checks(window.app_handle(), args.enabled).await?)
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub fn download_update(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    let args: Attempt = update_input(window.label(), request.body())?;
    Ok(app::update::download(window.app_handle(), &args.attempt_id)?)
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub fn cancel_update(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    let args: Attempt = update_input(window.label(), request.body())?;
    Ok(app::update::cancel(window.app_handle(), &args.attempt_id)?)
}

#[cfg(all(windows, target_arch = "x86_64"))]
#[tauri::command]
pub fn install_update(window: WebviewWindow, request: Request<'_>) -> Result<UpdateStatus, UpdateFailure> {
    let args: Approval = update_input(window.label(), request.body())?;
    if !args.confirm_restart { return Err(Fault::InvalidRequest.into()); }
    Ok(app::update::install(window.app_handle(), &args.attempt_id)?)
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
#[test]
fn updates_reject_non_card_windows_and_untrusted_inputs() {
    use serde_json::json;
    let payload = InvokeBody::Json(json!({"attemptId":"u7","confirmRestart":true}));
    assert!(update_input::<Approval>("card",&payload).is_ok());
    assert_eq!(update_input::<Approval>("selection-7-0",&payload).unwrap_err().code,Fault::Forbidden);
    for data in [
        json!({"enabled":true, "url":"https://example.invalid"}),
        json!({"attemptId":"u7","path":"private"}),
        json!({"attemptId":"u7","confirmRestart":true,"signature":"external"}),
        json!({"confirmRestart":true}), json!({"enabled":"true"}), json!([]),
    ] {
        let body = InvokeBody::Json(data);
        assert!(update_input::<Toggle>("card",&body).is_err());
        assert!(update_input::<Attempt>("card",&body).is_err());
        assert!(update_input::<Approval>("card",&body).is_err());
    }
}
