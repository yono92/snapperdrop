//! 업데이트는 사진 작업과 독립적으로 진행한다. 설치를 결정할 때만 사진 상태와 함께 잠근다.
use super::Backend;
use crate::{
    domain::update::{Approval, Engine, Fault, Phase, Preferences, Restart, Schedule, Snapshot},
    platform::update::{self as platform, Policy},
    storage::{cleanup::Checkpoint, update::Files, Store},
};
use std::{
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{menu::MenuItem, AppHandle, Emitter, Manager, Wry};
use tokio::sync::oneshot;

#[cfg(test)]
mod tests;

struct Flow {
    engine: Engine,
    stop: Option<oneshot::Sender<()>>,
}

struct Service {
    flow: Mutex<Flow>,
    prefs: tokio::sync::Mutex<Schedule>,
    files: Files,
    policy: Policy,
    started: AtomicBool,
    menu: Mutex<Option<MenuItem<Wry>>>,
}

impl Service {
    fn lock(&self) -> Result<MutexGuard<'_, Flow>, Fault> {
        self.flow.lock().map_err(|_| Fault::StorageFailed)
    }
}

fn service(app: &AppHandle) -> Result<tauri::State<'_, Service>, Fault> {
    app.try_state::<Service>().ok_or(Fault::Unsupported)
}

pub fn enabled(app: &AppHandle) -> bool { service(app).is_ok() }

// 카드 생성 전 확인해야 설치기가 재전달한 --capture로 화면을 찍지 않는다.
pub fn prepare(app: &AppHandle) -> bool {
    let Ok(config) = app.path().app_config_dir() else { return cfg!(any(feature="update-test",feature="update-production")); };
    let files = Files::new(&config);
    let has_marker = !matches!(files.pending(), Ok(None));
    let Some(policy) = Policy::configured(app) else { return has_marker; };
    if app.plugin(tauri_plugin_updater::Builder::new().build()).is_err() { return has_marker; }
    let loaded = files.preferences();
    let damaged = loaded.is_err();
    let prefs = loaded.unwrap_or_default();
    let mut engine = Engine::new(&app.package_info().version.to_string(), prefs.enabled);
    if damaged { engine.preference(false, Some(Fault::StorageFailed)); }
    app.manage(Service {
        flow: Mutex::new(Flow { engine, stop: None }),
        prefs: tokio::sync::Mutex::new(Schedule::new(prefs)),
        files, policy, started: AtomicBool::new(false), menu: Mutex::new(None),
    });
    has_marker
}

pub fn attach_menu(app: &AppHandle, item: MenuItem<Wry>) {
    if let Ok(s) = service(app) {
        if let Ok(mut slot) = s.menu.lock() { *slot = Some(item); };
    }
    notify(app, true);
}

fn notify(app: &AppHandle, tray: bool) {
    let Ok(s) = service(app) else { return; };
    let Ok((seq, phase)) = s.lock().map(|f| (f.engine.seq(), f.engine.phase())) else { return; };
    let _ = app.emit_to("card", "update-changed", serde_json::json!({"seq":seq}));
    if !tray { return; }
    let title = match phase {
        Phase::Available => "새 버전 보기",
        Phase::Checking => "업데이트 확인 중",
        Phase::Downloading => "다운로드 진행 상황",
        Phase::Ready => "설치 준비 완료",
        Phase::Installing | Phase::Rechecking => "업데이트 진행 중",
        Phase::Updated => "업데이트 완료",
        Phase::Current => "최신 버전 · 다시 확인",
        Phase::Failed => "업데이트 실패 · 자세히 보기",
        Phase::Idle => "업데이트 확인",
    };
    let menu = s.menu.lock().ok().and_then(|m| m.clone());
    if let Some(item) = menu {
        let _ = item.set_text(format!("{title} · v{}", app.package_info().version));
    }
}

pub fn ready(app: &AppHandle) {
    let Ok(s) = service(app) else { return; };
    if s.started.swap(true, Ordering::AcqRel) { return; }
    let restart = s.files.pending().and_then(|value| {
        if let Some(marker) = &value { s.files.consume(marker)?; }
        Ok(value)
    });
    let recovered = !matches!(&restart, Ok(None));
    if let Ok(mut flow) = s.lock() {
        match restart {
            Ok(Some(marker)) => flow.engine.restored(&marker),
            Err(_) => flow.engine.fail(Fault::RestartFailed),
            _ => {}
        }
    }
    notify(app, true);
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if recovered { tokio::time::sleep(Duration::from_secs(30)).await; }
        loop {
            automatic(&handle).await;
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
    });
}

pub fn status(app: &AppHandle) -> Result<Snapshot, Fault> {
    Ok(service(app)?.lock()?.engine.snapshot())
}

fn launch_check(app: &AppHandle, ticket: u64) {
    notify(app, true);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(s) = service(&app) else { return; };
        let latest = s.policy.latest(&app).await;
        let applied = s.lock().is_ok_and(|mut flow| flow.engine.checked(ticket, latest));
        if applied { notify(&app, true); }
    });
}

pub fn check(app: &AppHandle) -> Result<Snapshot, Fault> {
    let s = service(app)?;
    let (ticket, snapshot) = {
        let mut flow = s.lock()?;
        (flow.engine.check(), flow.engine.snapshot())
    };
    if let Some(ticket) = ticket { launch_check(app, ticket); }
    Ok(snapshot)
}

pub fn from_tray(app: &AppHandle) {
    let Ok(s) = service(app) else { return; };
    if !s.started.load(Ordering::Acquire) { return; }
    let Ok(current) = status(app) else { return; };
    if matches!(current.phase, Phase::Idle | Phase::Current) { let _ = check(app); }
    let Some(backend) = app.try_state::<Backend>() else { return; };
    if backend.lock().is_ok_and(|book| book.idle().is_ok()) && super::reveal(app, true, None).is_ok() {
        let _ = app.emit_to("card", "update-opened", ());
    }
}

async fn save(files: Files, prefs: Preferences) -> Result<(), Fault> {
    tauri::async_runtime::spawn_blocking(move || files.save(&prefs))
        .await.map_err(|_| Fault::StorageFailed)?
}

async fn automatic(app: &AppHandle) {
    let Ok(s) = service(app) else { return; };
    if !s.started.load(Ordering::Acquire) { return; }
    // 설정 파일 쓰기만 직렬화한다. 네트워크와 파일 I/O 동안 사진과 화면 상태 잠금은 없다.
    let mut clock = s.prefs.lock().await;
    let Ok(time) = SystemTime::now().duration_since(UNIX_EPOCH) else { return; };
    let now = Instant::now();
    let Some(next) = clock.due(time.as_secs(), now) else { return; };
    let Some(ticket) = s.lock().ok().and_then(|mut f| f.engine.check()) else { return; };
    if save(s.files.clone(), next.clone()).await.is_err() {
        clock.toggle(false);
        if let Ok(mut flow) = s.lock() {
            flow.engine.checked(ticket, Err(Fault::StorageFailed));
            flow.engine.preference(false, Some(Fault::StorageFailed));
        }
        drop(clock);
        notify(app, true);
        return;
    }
    clock.record(next, now);
    drop(clock);
    launch_check(app, ticket);
}

pub async fn set_checks(app: &AppHandle, enabled: bool) -> Result<Snapshot, Fault> {
    let s = service(app)?;
    let mut clock = s.prefs.lock().await;
    let mut next = clock.prefs.clone();
    next.enabled = enabled;
    let result = save(s.files.clone(), next).await;
    let active = result.is_ok() && enabled;
    clock.toggle(active);
    s.lock()?.engine.preference(active, result.err());
    drop(clock);
    notify(app, false);
    result?;
    if active { automatic(app).await; }
    status(app)
}

pub fn download(app: &AppHandle, id: &str) -> Result<Snapshot, Fault> {
    let s = service(app)?;
    let (cancel, cancelled) = oneshot::channel();
    let (transfer, initial) = {
        let mut flow = s.lock()?;
        let transfer = flow.engine.download(id)?;
        flow.stop = Some(cancel);
        (transfer, flow.engine.snapshot())
    };
    notify(app, true);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(s) = service(&app) else { return; };
        let ticket = transfer.ticket;
        let read = s.policy.download(&app, &transfer.release, |received,total| {
            let applied = s.lock().is_ok_and(|mut f| f.engine.progress(ticket, received, total));
            if applied { notify(&app, false); }
            applied
        });
        let result = tokio::select! {
            biased;
            _ = cancelled => return,
            data = read => data,
        };
        let applied = s.lock().is_ok_and(|mut flow| {
            if !flow.engine.downloaded(ticket, result) { return false; }
            flow.stop = None;
            true
        });
        if applied { notify(&app, true); }
    });
    Ok(initial)
}

pub fn cancel(app: &AppHandle, id: &str) -> Result<Snapshot, Fault> {
    let s = service(app)?;
    let result = {
        let mut flow = s.lock()?;
        flow.engine.cancel(id)?;
        if let Some(cancel) = flow.stop.take() { let _ = cancel.send(()); }
        flow.engine.snapshot()
    };
    notify(app, true);
    Ok(result)
}

pub fn install(app: &AppHandle, id: &str) -> Result<Snapshot, Fault> {
    let s = service(app)?;
    let backend = app.state::<Backend>();
    let (revision, approval, initial) = {
        // 설치와 사진 작업이 만날 때 잠금 순서는 항상 Book → Flow다.
        let book = backend.lock().map_err(|_| Fault::StorageFailed)?;
        let revision = book.idle_revision().map_err(|_| Fault::Busy)?;
        let mut flow = s.lock()?;
        let approval = flow.engine.recheck(id)?;
        (revision, approval, flow.engine.snapshot())
    };
    notify(app, true);
    let app = app.clone();
    tauri::async_runtime::spawn(async move { recheck(app, revision, approval).await; });
    Ok(initial)
}

fn checkpoint(records: &[(Arc<Store>, Vec<Duration>)]) -> Result<Vec<Checkpoint>, Fault> {
    records.iter().map(|(store, holds)| store.checkpoint(holds).map_err(|_| Fault::StorageFailed)).collect()
}

fn handoff(
    app: &AppHandle, files: &Files, approval: Approval, update: tauri_plugin_updater::Update,
) -> Result<(), Fault> {
    let backend = app.state::<Backend>();
    let records = backend.lock().map_err(|_| Fault::StorageFailed)?
        .install_holds(Instant::now()).map_err(|_| Fault::Busy)?;
    let _guards = checkpoint(&records)?;
    let marker = Restart {
        previous_version: app.package_info().version.to_string(),
        expected_version: approval.transfer.release.version,
    };
    files.mark(&marker)?;
    let result = platform::install(update, approval.bytes.as_slice());
    files.consume(&marker)?;
    result
}

async fn recheck(app: AppHandle, revision: u64, approval: Approval) {
    let Ok(s) = service(&app) else { return; };
    let ticket = approval.transfer.ticket;
    let verified = s.policy.revalidate(&app, &approval.transfer.release, approval.bytes.clone()).await;
    let backend = app.state::<Backend>();
    let reserved = match verified {
        Err(error) => {
            if let Ok(mut f) = s.lock() { f.engine.rechecked(ticket, Err(error)); }
            notify(&app, true);
            return;
        }
        Ok(update) => {
            let Ok(mut book) = backend.lock() else {
                if let Ok(mut f) = s.lock() { f.engine.rechecked(ticket, Err(Fault::StorageFailed)); }
                notify(&app, true);
                return;
            };
            let Ok(mut f) = s.lock() else { return; };
            match book.reserve_install(revision) {
                Ok(seq) if f.engine.rechecked(ticket, Ok(())) => Some((seq, update)),
                Ok(_) => { book.cancel_install(); None }
                Err(_) => { f.engine.rechecked(ticket, Err(Fault::Busy)); None }
            }
        }
    };
    notify(&app, true);
    let Some((seq, update)) = reserved else { return; };
    super::changed(&app, seq);
    let files = s.files.clone();
    let handle = app.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || handoff(&handle, &files, approval, update))
        .await.unwrap_or(Err(Fault::InstallFailed));
    // 설치기가 정상 실행된 경우 프로세스가 이미 종료됐다. 반환은 실패다.
    let seq = backend.lock().ok().map(|mut book| book.cancel_install());
    if let Ok(mut flow) = s.lock() { flow.engine.fail(outcome.err().unwrap_or(Fault::InstallFailed)); }
    if let Some(seq) = seq { super::changed(&app, seq); }
    notify(&app, true);
}
