#[cfg(feature = "shell-tauri")]
mod app;
#[cfg(feature = "shell-iced")]
mod app {
    pub mod core;
}
#[cfg(feature = "shell-tauri")]
mod commands;
mod domain;
#[cfg(feature = "shell-tauri")]
mod platform;
#[cfg(feature = "shell-iced")]
mod platform {
    #[cfg(windows)]
    pub mod capture;
    pub mod native;
}
#[cfg(feature = "shell-iced")]
mod iced_ui;
mod storage;

#[cfg(feature = "shell-tauri")]
use app::{desktop, Backend};
#[cfg(feature = "shell-tauri")]
use domain::launch;
#[cfg(feature = "shell-tauri")]
use tauri::{Manager, RunEvent, WindowEvent};

#[cfg(debug_assertions)]
fn fixture_count() -> Option<usize> {
    let mut args = std::env::args_os().skip(1);
    let count: usize = args.next()?.to_str()?.strip_prefix("--fixtures=")?.parse().ok()?;
    (args.next().is_none() && (1..=5).contains(&count)).then_some(count)
}

#[cfg(feature = "shell-iced")]
pub fn run() {
    if iced_ui::run().is_err() {
        eprintln!("Iced 시험 카드를 시작할 수 없습니다. 006의 디버그 실행 절차를 확인하세요.");
        std::process::exit(1);
    }
}

#[cfg(feature = "shell-tauri")]
pub fn run() {
    let mut args = std::env::args_os().skip(1).peekable();
    let first = if args.peek().is_some() { launch::parse(args) } else { None };
    let built = tauri::Builder::default()
        .manage(desktop::Desktop::new(first))
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(action) = launch::parse(args.into_iter().skip(1)) {
                desktop::invoke(app, action);
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot, commands::read_thumbnail,
            commands::start_drag, commands::hide_card,
            commands::begin_capture, commands::submit_region, commands::cancel_region,
            commands::copy_photo, commands::remove_photo,
            commands::show_recent, commands::forget_job,
            commands::card_ready, commands::desktop_status,
            commands::compose_photo, commands::restore_photos,
            commands::try_shortcut, commands::quit_app,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::get_update_status,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::check_update,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::set_update_checks,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::download_update,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::cancel_update,
            #[cfg(all(windows, target_arch = "x86_64"))]
            commands::install_update,
        ])
        .setup(move |app| {
            let root = app.path().app_cache_dir()?.join("transfers-v1");
            let backend = std::thread::spawn(move || Backend::prepare(root))
                .join().ok().and_then(Result::ok)
                .ok_or_else(|| std::io::Error::other("앱 전용 저장 공간을 준비할 수 없습니다"))?;
            app.manage(backend);
            #[cfg(all(windows, target_arch = "x86_64"))]
            let restarting = desktop::prepare_updates(app.handle());
            #[cfg(not(all(windows, target_arch = "x86_64")))]
            let restarting = false;
            let capture_first = first == Some(launch::Action::Capture) && !restarting;
            platform::window::open_card(app, capture_first)?;
            desktop::install(app.handle());
            if capture_first { desktop::watch_startup(app.handle().clone()); }
            app::maintain(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "card" { return; }
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let Some(state) = window.try_state::<Backend>() else { return; };
                if state.lock().is_ok_and(|board| board.idle().is_ok()) {
                    if let Ok(card) = app::card(window.app_handle()) {
                        let _ = desktop::hide(&card);
                    }
                }
            }
        })
        .build(tauri::generate_context!());

    match built {
        Ok(app) => app.run(|handle,event| {
            #[cfg(all(windows, target_arch = "x86_64"))]
            if let RunEvent::ExitRequested { api, .. } = &event {
                if handle.try_state::<Backend>().is_some_and(|s| s.lock().is_ok_and(|book| book.installing())) {
                    api.prevent_exit();
                }
            }
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { has_visible_windows: false, .. } = &event {
                desktop::invoke(handle, launch::Action::Recent);
            }
            if let RunEvent::Exit = event {
                if let Some(backend) = handle.try_state::<Backend>() { backend.seal(); }
            }
        }),
        Err(_) => {
            eprintln!("SnapperDrop을 시작할 수 없습니다. 저장 공간과 실행 환경을 확인해 주세요.");
            std::process::exit(1);
        }
    }
}
