use super::*;
use crate::iced_ui::integration::{Event as WinEvent, Intent, PrintStatus};
use keyboard::key::Named;
use native::{desktop::PrintResult, integration::Login};

#[test]
fn sign_in_stays_dormant_unless_unreachable_for_ten_seconds() {
    for mode in ["tray", "card", "recent", "delayed", "manual", "capture"] {
        let root = tempfile::tempdir().unwrap();
        let (mut app, _) = Trial::prepare(
            Startup {
                base: root.path().into(),
                first: Launch::SignIn,
                prefs: Preferences { start_in_tray: mode != "card", ..Default::default() },
                fixtures: false,
                settings_file: None,
                events: None,
                desktop: None,
            },
            root.path().to_owned(),
        );
        if mode == "card" {
            assert_eq!(app.card.phase, Phase::Opening);
            assert_eq!(app.page, Page::Main);
            continue;
        }
        let end = app.windows.recover_at.unwrap();
        assert!(end > Instant::now() + Duration::from_secs(9));
        let _ = app.tick(end - Duration::from_millis(1));
        assert_eq!(app.card.phase, Phase::Dormant);
        match mode {
            "delayed" => {
                let _ = app.handle_signal(Signal::TrayReady);
            }
            "manual" => {
                let _ = app.invoke(Action::Recent);
            }
            "capture" => {
                let _ = app.capture(false);
            }
            "recent" => app.keys[1] = true,
            _ => {}
        }
        let _ = app.tick(end);
        assert!(app.windows.recover_at.is_none());
        assert_eq!(app.page == Page::Settings, mode == "tray");
        assert_eq!(app.work.is_some(), mode == "capture");
        assert_eq!(app.card.phase == Phase::Opening, matches!(mode, "manual" | "tray"));
    }
}

#[test]
fn capture_only_once_after_menu_closes_and_cancel_keeps_prior_group() {
    for page in [Page::Main, Page::Folded, Page::History] {
        let (_dir, mut app) = desktop();
        capture_example(&mut app, Instant::now(), Capture::New {}, 24, 16);
        let original = app.job.as_ref().unwrap().id.clone();
        let _ = app.show(page);
        app.windows.active = Some(6);
        let _ = app.handle_signal(Signal::PrintScreen(5));
        assert!(app.work.is_none());
        if page == Page::Main {
            let menu = open_tray(&mut app);
            let _ = app.handle_signal(Signal::PrintScreen(6));
            let _ = app.handle_signal(Signal::PrintScreen(6));
            assert!(app.work.is_none());
            let _ = app.update(Message::Closed(menu));
        } else {
            let _ = app.handle_signal(Signal::PrintScreen(6));
        }
        let work = app.work.unwrap();
        for _ in 0..5 {
            let _ = app.handle_signal(Signal::PrintScreen(6));
        }
        assert_eq!(app.work, Some(work));
        assert!(app.deferred.is_none());
        let _ = app.update(Message::Closed(app.card.key.id));
        let _ = app.handle_signal(Signal::PrintScreen(6));
        let _ = app.update(Message::Selected(work.0, Err(Code::Cancelled)));
        assert!(app.work.is_none() && app.deferred.is_none());
        assert_eq!(app.job.as_ref().unwrap().id, original);
        assert_eq!(app.jobs.len(), 1);
    }
}

#[test]
fn print_screen_does_not_interrupt_recording_editor_drag_or_confirmation() {
    let (_dir, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 24);
    app.windows.active = Some(12);
    let _ = app.edit(editor::Command::Open);
    let _ = app.handle_signal(Signal::PrintScreen(12));
    assert!(app.editor.is_some() && app.work.is_none());
    for page in [Page::Reveal, Page::Forget, Page::Clear, Page::Integration, Page::Settings] {
        let _ = app.show(page);
        let _ = app.handle_signal(Signal::PrintScreen(12));
        assert!(app.work.is_none() && app.deferred.is_none());
        assert_eq!(app.page, page);
    }
    app.recording = Some(Binding::Recent);
    let _ = app.handle_signal(Signal::PrintScreen(12));
    assert_eq!(app.recording, Some(Binding::Recent));
    let _ = app.show(Page::Main);
    app.card.active = Some(13);
    let _ = app.handle_signal(Signal::PrintScreen(12));
    assert!(app.work.is_none() && app.deferred.is_none());
}

#[test]
fn print_results_match_request_and_report_rollback_and_release_errors() {
    let (_root, mut app) = desktop();
    let ticket = app.windows.simulate_request(true, false);
    let result = PrintResult { ticket, enable: true, active: Some(5), release_failed: false };
    app.finish_print(PrintResult { ticket: ticket + 1, ..result });
    app.finish_print(PrintResult { enable: false, ..result });
    assert!(app.windows.busy() && app.windows.active.is_none());
    app.finish_print(PrintResult { active: None, ..result });
    assert_eq!(app.windows.status, PrintStatus::Conflict);
    assert!(!app.prefs.print_screen_enabled);
    let ticket = app.windows.simulate_request(true, false);
    app.finish_print(PrintResult { ticket, ..result });
    assert_eq!(app.windows.active, Some(5));
    assert!(Preferences::load(app.settings_file.as_deref()).print_screen_enabled);
    let ticket = app.windows.simulate_request(false, false);
    app.finish_print(PrintResult { ticket, enable: false, release_failed: true, ..result });
    assert_eq!(app.windows.status, PrintStatus::ReleaseFailed);
    assert_eq!(app.windows.active, Some(5));
    app.settings_file = None;
    let ticket = app.windows.simulate_request(false, false);
    app.finish_print(PrintResult { ticket, enable: false, active: None, ..result });
    assert_eq!(app.windows.status, PrintStatus::SaveFailed);
    assert!(app.prefs.print_screen_enabled && app.windows.active.is_none());
    let ticket = app.windows.simulate_request(true, true);
    app.finish_print(PrintResult { ticket, ..result });
    assert!(app.windows.active.is_some() && app.prefs.print_screen_enabled);
    assert_eq!(app.windows.status, PrintStatus::SaveFailed);
}

#[test]
fn keyboard_opens_settings_respects_disabled_controls_and_returns() {
    let (_root, mut app) = desktop();
    let id = app.card.key.id;
    for _ in 0..2 {
        let _ = app.update(menu_key(id, Named::Tab));
        let _ = app.update(menu_key(id, Named::Enter));
    }
    assert_eq!(app.page, Page::Integration);
    app.windows.login = Login::UserDisabled;
    let _ = app.windows_event(WinEvent::Login(99, Login::Enabled));
    assert!(!app.integration_actions().contains(&Intent::Tray(false)));
    assert_eq!(app.windows.login, Login::UserDisabled);
    let _ = app.update(Message::Key(id, keyboard::Key::Named(Named::Tab), keyboard::Modifiers::SHIFT));
    assert_eq!(app.windows.focus, Some(Intent::Back));
    let _ = app.update(menu_key(id, Named::Space));
    assert_eq!(app.page, Page::Settings);
    let _ = app.show(Page::Integration);
    app.windows.login = Login::Registered;
    let _ = app.control(Control::Windows(Intent::Tray(false)));
    assert!(!Preferences::load(app.settings_file.as_deref()).start_in_tray);
    let _ = app.update(menu_key(id, Named::Escape));
    assert_eq!(app.page, Page::Settings);
}
