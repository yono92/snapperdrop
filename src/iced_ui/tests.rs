use super::*;
mod ai_sharing;

#[cfg(windows)]
mod integration;
#[cfg(feature = "card-preview")]
mod render;

fn open_tray(app: &mut Trial) -> window::Id {
    let _ = app.update(Message::Signal(Signal::Tray { x: -120, y: 900 }));
    let id = app.popup.as_ref().unwrap().id;
    let _ = app.update(Message::Ready(id));
    id
}

fn menu_key(id: window::Id, key: keyboard::key::Named) -> Message {
    Message::Key(id, keyboard::Key::Named(key), keyboard::Modifiers::empty())
}

#[test]
fn tray_escape_blur_and_toggle_only_dismiss_the_current_menu() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let key = app.card.key;
    let _ = app.control(Control::Menu(true));
    let first = open_tray(&mut app);
    assert_ne!(key.id, first);
    assert!(!app.menu_open && !app.should_fold(app.last_input + Duration::from_secs(7)));
    let _ = app.update(Message::Blur(key.id));
    let _ = app.update(menu_key(first, keyboard::key::Named::Escape));
    let _ = app.update(Message::TrayAction(first, tray::Item::Quit));
    let _ = app.update(Message::Closed(first));
    assert!(app.popup.is_none() && app.book.idle().is_ok());
    let second = open_tray(&mut app);
    let _ = app.update(Message::Closed(first));
    let _ = app.update(Message::TrayAction(first, tray::Item::Quit));
    assert_eq!(app.popup.as_ref().unwrap().id, second);
    let _ = app.update(Message::Blur(second));
    let _ = app.update(Message::Closed(second));
    assert!(app.popup.is_none() && app.book.idle().is_ok());
    let _ = app.edit(editor::Command::Open);
    let third = open_tray(&mut app);
    let _ = app.update(Message::Signal(Signal::Tray { x: -120, y: 900 }));
    assert_eq!(app.popup.as_ref().unwrap().id, third);
    let _ = app.update(Message::Closed(third));
    assert!(app.popup.is_none() && app.page == Page::Editor && app.editor.is_some());
    assert_eq!(app.card.key, key);
    assert_eq!(app.card.phase, Phase::Ready);
}

#[test]
fn tray_keyboard_wraps_and_settings_can_reopen_a_dormant_card() {
    use keyboard::key::Named;
    let (_root, mut app) = desktop();
    let _ = app.update(Message::Closed(app.card.key.id));
    let id = open_tray(&mut app);
    for (key, expected) in [
        (Named::ArrowUp, tray::Item::Quit),
        (Named::ArrowDown, tray::Item::Capture),
        (Named::ArrowDown, tray::Item::Recent),
        (Named::ArrowDown, tray::Item::Settings),
    ] {
        let _ = app.update(menu_key(id, key));
        assert_eq!(app.popup.as_ref().unwrap().selected(), Some(expected));
    }
    let _ = app.update(menu_key(id, Named::Enter));
    let _ = app.update(Message::Blur(id));
    assert_eq!(app.card.phase, Phase::Dormant);
    let _ = app.update(Message::Closed(id));
    assert!(app.popup.is_none() && app.page == Page::Settings && app.card.phase == Phase::Opening);
    let _ = app.update(Message::Ready(app.card.key.id));
    let id = open_tray(&mut app);
    let _ = app.update(Message::TrayAction(id, tray::Item::Recent));
    let _ = app.update(Message::Closed(id));
    assert_eq!(app.page, Page::Main);
    assert!(!app.status.is_empty());
    let id = open_tray(&mut app);
    let _ = app.update(Message::TrayAction(id, tray::Item::Quit));
    assert!(app.book.idle().is_ok());
    let _ = app.update(Message::Closed(id));
    assert!(app.book.idle().is_err());
}

#[test]
fn tray_capture_and_hotkey_wait_for_the_menu_and_then_the_card() {
    for hotkey in [false, true] {
        let (_root, mut app) = desktop();
        let id = open_tray(&mut app);
        let _ = app.update(if hotkey {
            Message::Signal(Signal::Invoke(Action::Capture))
        } else {
            Message::TrayAction(id, tray::Item::Capture)
        });
        let _ = app.update(Message::TrayAction(id, tray::Item::Quit));
        let _ = app.update(Message::Blur(id));
        assert!(app.work.is_none() && app.card.phase == Phase::Ready);
        let _ = app.update(Message::Closed(id));
        let ticket = app.capture_after_close.unwrap();
        assert_eq!(app.card.phase, Phase::Closing);
        assert!(app.popup.is_none() && app.book.selecting(ticket));
        let _ = app.update(Message::Closed(id));
        let _ = app.update(Message::Signal(Signal::Tray { x: 100, y: 100 }));
        assert!(app.popup.is_none() && app.capture_after_close == Some(ticket));
    }
}

#[test]
fn tray_hotkey_while_opening_never_shows_or_reuses_the_new_window() {
    let (_root, mut app) = desktop();
    let _ = app.show(Page::Settings);
    let _ = app.update(Message::Signal(Signal::Tray { x: 50, y: 50 }));
    let id = app.popup.as_ref().unwrap().id;
    let _ = app.update(Message::Signal(Signal::Invoke(Action::Recent)));
    let _ = app.update(Message::Ready(id));
    let _ = app.update(menu_key(id, keyboard::key::Named::ArrowDown));
    assert!(app.popup.as_ref().unwrap().selected().is_none());
    assert_eq!(app.page, Page::Settings);
    let _ = app.update(Message::Closed(id));
    assert_eq!(app.page, Page::Main);
    assert!(app.popup.is_none() && app.work.is_none());
}

#[test]
fn tray_rejects_active_drag_and_unavailable_icon() {
    let (_root, mut app) = desktop();
    app.card.active = Some(3);
    let _ = app.update(Message::Signal(Signal::Tray { x: 0, y: 0 }));
    assert!(app.popup.is_none());
    app.card.active = None;
    let id = open_tray(&mut app);
    let _ = app.update(Message::Signal(Signal::Disconnected));
    let _ = app.update(Message::Closed(id));
    let _ = app.update(Message::Signal(Signal::Tray { x: 0, y: 0 }));
    assert!(app.popup.is_none() && !app.tray && app.page == Page::Settings);
}

#[test]
fn tray_request_survives_closing_and_a_later_recent_request() {
    let (_root, mut app) = desktop();
    let old = app.card.key.id;
    let _ = app.capture(false);
    let ticket = app.work.unwrap().0;
    let _ = app.update(Message::Signal(Signal::Tray { x: -33, y: 123 }));
    let _ = app.update(Message::Closed(old));
    assert_eq!(app.pending_tray, Some((-33, 123)));
    assert!(app.popup.is_none());
    let _ = app.update(Message::Selected(ticket, Err(Code::Cancelled)));
    let _ = app.update(Message::Signal(Signal::Invoke(Action::Recent)));
    let _ = app.update(Message::Ready(app.card.key.id));
    assert!(app.popup.is_some() && app.pending_tray.is_none());
}

#[test]
fn navigating_and_folding_keep_the_same_thumbnail_handle() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let _ = app.show(Page::Main);
    let before = app.thumbnails[0].id();
    for page in [Page::Folded, Page::Settings, Page::Main] {
        let _ = app.show(page);
        assert_eq!(before, app.thumbnails[0].id());
    }
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let _ = app.show(Page::Main);
    assert_ne!(before, app.thumbnails[0].id());
}

#[test]
fn tray_click_after_capture_waits_for_the_new_card_and_runs_once() {
    for during_save in [true, false] {
        let (_root, mut app) = desktop();
        let old = app.card.key.id;
        let _ = app.capture(false);
        let ticket = app.work.unwrap().0;
        let _ = app.update(Message::Closed(old));
        app.book.prepare_capture(ticket, Instant::now()).unwrap();
        let click = Message::Signal(Signal::Tray { x: -140, y: 860 });
        if during_save {
            let _ = app.update(click.clone());
        }
        assert!(app.popup.is_none());
        let pixels = image::RgbaImage::new(32, 18);
        let files = Store::captured(&app.root, None, pixels).unwrap();
        let _ = app.update(Message::Completed(ticket, Ok(Some(Arc::new(files)))));
        assert_eq!(app.card.phase, Phase::Opening);
        if !during_save {
            let _ = app.update(Message::Signal(Signal::Invoke(Action::Recent)));
            assert_eq!(app.deferred, Some(Action::Recent));
            let _ = app.update(click);
        }
        let _ = app.update(Message::Ready(old));
        assert!(app.popup.is_none());
        let current = app.card.key.id;
        let _ = app.update(Message::Ready(current));
        let menu = app.popup.as_ref().unwrap().id;
        assert!(app.pending_tray.is_none());
        let _ = app.update(Message::Ready(menu));
        let _ = app.update(Message::TrayAction(menu, tray::Item::Settings));
        let _ = app.update(Message::Closed(menu));
        let _ = app.update(Message::Ready(current));
        assert!(app.popup.is_none());
        assert_eq!(app.page, Page::Settings);
        assert_eq!(app.thumbnails.len(), 1);
    }
}

#[cfg(unix)]
#[test]
fn native_settings_requested_during_capture_wait_for_the_matching_card() {
    let (_root, mut app) = desktop();
    let old = app.card.key.id;
    let _ = app.capture(false);
    let ticket = app.work.unwrap().0;
    let _ = app.update(Message::Closed(old));
    let _ = app.update(Message::Signal(Signal::Settings));
    assert!(app.pending_settings);
    let _ = app.update(Message::Selected(ticket, Err(Code::Cancelled)));
    let _ = app.update(Message::Ready(old));
    assert!(app.pending_settings);
    let _ = app.update(Message::Ready(app.card.key.id));
    assert!(!app.pending_settings);
    assert_eq!(app.page, Page::Settings);
}

#[test]
fn recovered_tray_can_open_settings_from_a_folded_card() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let _ = app.show(Page::Folded);
    app.tray = false;
    let _ = app.update(Message::Signal(Signal::TrayReady));
    let menu = open_tray(&mut app);
    let _ = app.update(Message::TrayAction(menu, tray::Item::Settings));
    let _ = app.update(Message::Closed(menu));
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.thumbnails.len(), 1);
}

#[test]
fn more_menu_pauses_folding_and_never_arms_a_photo() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let key = app.card.key;
    let seq = app.seq;
    let _ = app.update(Message::Move(key.id, Point::new(20., 70.)));
    let _ = app.update(Message::Control(key, seq, Control::Menu(true)));
    let _ = app.update(Message::Press(key, seq, Target::Photo(0)));
    assert!(app.menu_open && app.card.gesture.is_none());
    let _ = app.update(Message::Leave(key.id));
    assert!(!app.should_fold(app.last_input + Duration::from_secs(7)));
    let _ = app.update(Message::Key(
        key.id,
        keyboard::Key::Named(keyboard::key::Named::Escape),
        keyboard::Modifiers::empty(),
    ));
    assert!(!app.menu_open && app.page == Page::Main && app.card.phase == Phase::Ready);
    let _ = app.control(Control::Menu(true));
    let _ = app.update(Message::Blur(key.id));
    assert!(!app.menu_open);
    let _ = app.control(Control::Menu(true));
    let _ = app.control(Control::Page(Page::Settings));
    assert!(!app.menu_open && app.page == Page::Settings);
    assert_eq!(app.job.as_ref().unwrap().photos.len(), 1);
}

#[test]
fn main_card_fits_the_capture_and_all_five_tiles() {
    let (_root, mut app) = desktop();
    for (w, h, height) in [(160, 90, 293.), (160, 100, 314.), (5, 150, 374.), (150, 5, 216.)] {
        capture_example(&mut app, Instant::now(), Capture::New {}, w, h);
        let config = card::layout(&app);
        assert_eq!(config.size, Size::new(360., height));
        assert!(!config.decorations);
        #[cfg(windows)]
        assert!(config.platform_specific.undecorated_shadow);
    }
    for height in [276., 246., 354., 354.] {
        let mode = append(&app);
        capture_example(&mut app, Instant::now(), mode, 32, 18);
        assert_eq!(card::layout(&app).size.height, height);
    }
}

#[test]
fn trial_card_is_compact_and_stays_in_the_work_area() {
    for count in 0..=5 {
        let settings = card::settings(count);
        assert!(!settings.decorations);
        assert!(settings.size.width <= 324. && settings.size.height <= 304.);
        let work = Size::new(1280., 672.);
        let at = card::corner(settings.size, work);
        assert_eq!(at.x + settings.size.width, work.width - 12.);
        assert_eq!(at.y + settings.size.height, work.height - 12.);
        assert_eq!(card::corner(settings.size, Size::new(50., 40.)), Point::ORIGIN);
    }
}

fn card() -> CardWindow {
    let mut card = CardWindow::new(window::Id::unique());
    card.phase = Phase::Ready;
    card
}

#[test]
fn only_the_original_card_generation_can_arm_a_drag() {
    let mut card = card();
    card.moved(Point::new(10., 10.));
    let mut invalid = card.key;
    invalid.generation += 1;
    card.press(invalid, Target::Bundle);
    assert!(card.gesture.is_none());
    invalid = card.key;
    invalid.id = window::Id::unique();
    card.press(invalid, Target::Bundle);
    assert!(card.gesture.is_none());
    invalid = card.key;
    invalid.role = Role::Selection;
    card.press(invalid, Target::Bundle);
    assert!(card.gesture.is_none());
    card.press(card.key, Target::Photo(1));
    assert_eq!(card.moved(Point::new(18., 10.)), Some(Target::Photo(1)));
    card.phase = Phase::Closing;
    card.press(card.key, Target::Bundle);
    assert!(card.gesture.is_none());
}

#[test]
fn one_press_cannot_change_target_or_start_another_drag_while_busy() {
    let mut card = card();
    card.moved(Point::new(14., 12.));
    card.press(card.key, Target::Photo(1));
    card.press(card.key, Target::Bundle);
    assert_eq!(card.moved(Point::new(25., 12.)), Some(Target::Photo(1)));
    card.active = Some(5);
    card.press(card.key, Target::Bundle);
    assert!(card.gesture.is_none());
    assert!(!card.complete(5));
    card.press(card.key, Target::Bundle);
    assert_eq!(card.moved(Point::new(35., 12.)), Some(Target::Bundle));
}

#[test]
fn click_motion_release_and_repeated_moves_do_not_create_extra_attempts() {
    let mut card = card();
    assert_eq!(card.moved(Point::new(15., 15.)), None);
    card.press(card.key, Target::Photo(1));
    assert_eq!(card.moved(Point::new(16., 16.)), None);
    card.gesture = None;
    assert_eq!(card.moved(Point::new(37., 30.)), None);
    card.press(card.key, Target::Bundle);
    assert_eq!(card.moved(Point::new(45., 31.)), Some(Target::Bundle));
    assert_eq!(card.moved(Point::new(64., 35.)), None);
}

#[test]
fn close_waits_for_the_right_attempt_and_rejects_new_input() {
    let mut card = card();
    card.moved(Point::new(10., 10.));
    card.active = Some(11);
    assert!(!card.request_close());
    assert_eq!(card.phase, Phase::Waiting);
    card.press(card.key, Target::Bundle);
    assert!(card.gesture.is_none());
    assert!(!card.complete(10));
    assert_eq!(card.active, Some(11));
    assert!(card.complete(11));
    assert_eq!(card.phase, Phase::Closing);
    assert!(!card.complete(11));
}

mod recording;
fn desktop() -> (tempfile::TempDir, Trial) {
    let root = tempfile::tempdir().unwrap();
    let (mut app, _) = Trial::prepare(
        Startup {
            prefs: Preferences::default(),
            settings_file: Some(root.path().join("settings.json")),
            first: Launch::User(Action::Recent),
            fixtures: false,
            events: None,
            base: root.path().to_owned(),
            desktop: None,
        },
        root.path().to_owned(),
    );
    app.card.phase = Phase::Ready;
    app.tray = true;
    (root, app)
}

#[test]
fn update_checks_are_optional_and_never_restart_for_an_unsolicited_event() {
    use super::updates::{Event, Intent};
    let (_root, mut app) = desktop();
    app.updater.portable = true;
    let _ = app.show(Page::Settings);
    let _ = app.control(Control::Update(Intent::Automatic(false)));
    assert!(!Preferences::load(app.settings_file.as_deref()).auto_update_check);
    let _ = app.update(Message::Update(Event::Timer));
    assert!(!app.updater.checking());
    let _ = app.update(Message::Update(Event::Downloaded(Some(Arc::new(crate::updates::Staged::default())))));
    assert!(!app.updater.ready());
    let _ = app.control(Control::Update(Intent::Install));
    assert!(app.book.idle().is_ok());
    assert!(app.updater.can_check());
    app.fixtures = true;
    let _ = app.control(Control::Update(Intent::Check));
    assert!(!app.updater.checking());
}

fn capture_example(app: &mut Trial, time: Instant, mode: Capture, w: u32, h: u32) {
    let ticket = app.book.begin_capture(mode, time).unwrap();
    let old = app.book.prepare_capture(ticket, time).unwrap();
    let pixels = image::RgbaImage::from_pixel(w, h, image::Rgba([90, 91, 92, 255]));
    let files = Store::captured(&app.root, old.as_deref(), pixels).unwrap();
    app.book.commit_capture(ticket, Arc::new(files), (w, h), time).unwrap();
    app.refresh();
}

fn append(app: &Trial) -> Capture {
    let job = app.job.as_ref().unwrap();
    Capture::Append { job_id: job.id.clone(), revision: job.revision }
}

#[test]
fn mixed_capture_failures_preserve_the_previous_bundle_and_allow_retry() {
    let (_root, mut app) = desktop();
    let time = Instant::now();
    capture_example(&mut app, time, Capture::New {}, 36, 42);
    let mode = append(&app);
    capture_example(&mut app, time, mode, 48, 22);
    let saved = app.job.clone().unwrap();
    for error in [
        Code::Cancelled,
        Code::PermissionDenied,
        Code::WindowFailed,
        Code::AreaUnavailable,
        Code::InvalidSelection,
        Code::DisplayChanged,
        Code::CaptureFailed,
    ] {
        let _ = app.capture(true);
        let ticket = app.work.unwrap().0;
        app.card.phase = Phase::Dormant;
        app.capture_after_close = None;
        let _ = app.selected(ticket, Err(error));
        assert_eq!(app.job.as_ref(), Some(&saved));
        assert_eq!(app.thumbnails.len(), 2);
        assert!(app.work.is_none() && app.book.idle().is_ok());
        let _ = app.update(Message::Ready(app.card.key.id));
    }
    for (w, h) in [(80, 40), (20, 13), (65, 41)] {
        let mode = append(&app);
        capture_example(&mut app, time, mode, w, h);
    }
    let full = app.job.as_ref().unwrap();
    assert_eq!(
        full.photos.iter().map(|p| (p.width_px, p.height_px)).collect::<Vec<_>>(),
        [(36, 42), (48, 22), (80, 40), (20, 13), (65, 41)]
    );
    let mode = append(&app);
    assert_eq!(app.book.begin_capture(mode, time), Err(Code::BundleFull));
}

#[test]
#[cfg(unix)]
fn mode_is_one_shot_and_preserves_the_append_job_on_cancel() {
    use native::CaptureTarget;
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 50, 30);
    let original = app.job.as_ref().unwrap().id.clone();
    let _ = app.control(Control::Capture(true));
    assert_eq!(app.page, Page::Pick(true));
    assert!(app.work.is_none());
    let _ = app.control(Control::Pick(CaptureTarget::Window));
    let id = app.capture_after_close.take().unwrap();
    assert_eq!(app.capture_target, CaptureTarget::Window);
    app.card.phase = Phase::Dormant;
    let _ = app.selected(id, Err(Code::Cancelled));
    assert_eq!(app.job.as_ref().unwrap().id, original);
    let _ = app.update(Message::Ready(app.card.key.id));
    let _ = app.invoke(Action::Capture);
    assert_eq!(app.capture_target, CaptureTarget::Area);
}

#[test]
fn ready_replays_capture_once_and_rejects_old_window_and_cancelled_ticket() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 50, 30);
    let old = app.card.key;
    let original = app.job.as_ref().unwrap().id.clone();
    app.card.phase = Phase::Opening;
    for action in [Action::Recent, Action::Capture, Action::Capture, Action::Recent] {
        let _ = app.invoke(action);
    }
    assert_eq!(app.deferred, Some(Action::Capture));
    let _ = app.update(Message::Ready(old.id));
    let ticket = app.work.unwrap().0;
    assert!(app.capture_after_close == Some(ticket));
    let _ = app.update(Message::Ready(old.id));
    let _ = app.invoke(Action::Capture);
    assert_eq!(app.work, Some((ticket, work::Kind::Capture)));
    // 시험에서는 운영체제 선택 창을 열지 않고 취소 응답만 전달한다.
    app.card.phase = Phase::Dormant;
    app.capture_after_close = None;
    let _ = app.selected(ticket, Err(Code::Cancelled));
    assert_eq!(app.job.as_ref().unwrap().id, original);
    assert_ne!(app.card.key, old);
    let _ = app.update(Message::Closed(old.id));
    let _ = app.update(Message::Ready(app.card.key.id));
    let _ = app.capture(true);
    let next = app.work.unwrap().0;
    let _ = app.selected(ticket, Err(Code::DisplayChanged));
    assert_eq!(app.work, Some((next, work::Kind::Capture)));
    app.card.phase = Phase::Dormant;
    app.capture_after_close = None;
    let _ = app.selected(next, Err(Code::DisplayChanged));
    assert_eq!(app.job.as_ref().unwrap().id, original);
    assert_eq!(app.thumbnails.len(), 1);
    assert!(app.book.idle().is_ok());
}

#[test]
fn fold_pause_restore_expire_and_stale_controls_are_scoped_to_the_current_job() {
    use crate::domain::JOB_TTL;
    let (_root, mut app) = desktop();
    let now = Instant::now();
    capture_example(&mut app, now, Capture::New {}, 40, 24);
    let first = app.job.as_ref().unwrap().id.clone();
    let stale = Message::Control(app.card.key, app.seq, Control::Remove(0));
    capture_example(&mut app, now + Duration::from_secs(45), Capture::New {}, 80, 60);
    let newest = app.job.as_ref().unwrap().id.clone();
    let _ = app.update(stale);
    assert!(app.book.idle().is_ok());
    let _ = app.update(Message::Key(
        app.card.key.id,
        keyboard::Key::Character("r".into()),
        keyboard::Modifiers::empty(),
    ));
    assert_eq!(app.page, Page::History);
    let _ = app.update(Message::Key(
        app.card.key.id,
        keyboard::Key::Character("2".into()),
        keyboard::Modifiers::empty(),
    ));
    assert_eq!(app.job.as_ref().unwrap().id, first);
    let before = app.last_input;
    let later = before + Duration::from_secs(6);
    assert!(!app.should_fold(before + Duration::from_millis(5999)));
    app.pointer = true;
    assert!(!app.should_fold(later));
    app.pointer = false;
    app.card.gesture = Some((Point::ORIGIN, Target::Photo(0)));
    assert!(!app.should_fold(later));
    app.card.gesture = None;
    let _ = app.tick(later);
    assert_eq!(app.page, Page::Folded);
    let _ = app.invoke(Action::Recent);
    assert_eq!(app.job.as_ref().unwrap().id, newest);
    let _ = app.edit(editor::Command::Open);
    assert!(!app.should_fold(later));
    let _ = app.tick(now + JOB_TTL);
    assert_eq!(app.jobs.len(), 1);
    assert!(app.editor.is_some());
    assert!(app.book.thumbnail(&first, "p1", now + JOB_TTL).is_err());
    let _ = app.tick(now + JOB_TTL + Duration::from_secs(45));
    assert_eq!(app.page, Page::Main);
    assert!(app.editor.is_none() && app.thumbnails.is_empty() && app.jobs.is_empty());
}

#[test]
fn remove_in_progress_blocks_transfer_and_closed_card_discards_preview() {
    let (_root, mut app) = desktop();
    let now = Instant::now();
    capture_example(&mut app, now, Capture::New {}, 50, 40);
    let job = app.job.as_ref().unwrap();
    let (ticket, _, _) = app.book.edit(&job.id, job.revision, &job.photos[0].id, now).unwrap();
    assert!(matches!(app.start(Target::Photo(0)), Err(Code::Busy)));
    app.book.abort(ticket);
    let _ = app.close();
    let _ = app.update(Message::Closed(app.card.key.id));
    assert_eq!(app.card.phase, Phase::Dormant);
    assert!(app.thumbnails.is_empty());
    let _ = app.invoke(Action::Recent);
    assert_eq!(app.thumbnails.len(), 1);
    assert_eq!(app.card.phase, Phase::Opening);
}

#[test]
fn editor_keyboard_exposes_localized_tools_layouts_and_safe_cancel() {
    use crate::domain::composition::{Layout, Tool};
    use keyboard::{key::Named, Key, Modifiers};
    for lang in [Language::English, Language::Korean] {
        let (_root, mut app) = desktop();
        app.lang = lang;
        let now = Instant::now();
        capture_example(&mut app, now, Capture::New {}, 80, 40);
        assert!(app.help_choices().iter().any(|(name, _)| *name == lang.edit()));
        let mode = append(&app);
        capture_example(&mut app, now, mode, 30, 72);
        let choose = |app: &mut Trial, label| {
            let index = app.help_choices().iter().position(|(name, _)| *name == label).unwrap();
            app.help.focus = Some(index);
            assert!(app.focus_label().unwrap().contains(label));
            let _ = app.support_key(&Key::Named(Named::Enter), Modifiers::empty()).unwrap();
        };
        choose(&mut app, lang.combine());
        assert_eq!(app.page, Page::Editor);
        assert_eq!(app.help_choices().len(), 11);
        #[cfg(target_os = "linux")]
        accessibility::assert_editor_tree(&app);
        choose(&mut app, lang.horizontal());
        assert_eq!(app.editor.as_ref().unwrap().layout(), Layout::Horizontal);
        choose(&mut app, lang.arrow());
        assert_eq!(app.editor.as_ref().unwrap().tool, Tool::Arrow);
        let entries = app.help_choices();
        for (name, control) in &entries {
            if *name == lang.horizontal() || *name == lang.arrow() {
                assert_eq!(app.choice_state(control), Some(true));
            }
        }
        assert!(entries.iter().any(|(name, _)| *name == lang.join_h()));
        choose(&mut app, lang.edit_point());
        let _ = app.support_key(&Key::Named(Named::Tab), Modifiers::empty());
        for key in [Named::ArrowRight, Named::ArrowDown, Named::Enter] {
            let _ = app.update(Message::Key(app.card.key.id, Key::Named(key), Modifiers::SHIFT));
        }
        assert_eq!(app.editor.as_ref().unwrap().count(), 1);
        choose(&mut app, lang.undo());
        assert_eq!(app.editor.as_ref().unwrap().count(), 0);
        choose(&mut app, lang.redo());
        assert_eq!(app.editor.as_ref().unwrap().count(), 1);
        choose(&mut app, lang.cancel_edit());
        assert_eq!(app.page, Page::Main);
        assert!(app.job.as_ref().unwrap().result.is_none());
    }
}

#[test]
fn editor_two_points_keyboard_undo_and_target_changes_do_not_modify_sources() {
    use crate::domain::composition::{Layout as Direction, Tool as Pen};
    use editor::Command::*;
    use keyboard::key::Named;
    let (_root, mut app) = desktop();
    let now = Instant::now();
    capture_example(&mut app, now, Capture::New {}, 80, 40);
    let mode = append(&app);
    capture_example(&mut app, now, mode, 30, 72);
    let _ = app.update(Message::Key(
        app.card.key.id,
        keyboard::Key::Character("e".into()),
        keyboard::Modifiers::empty(),
    ));
    assert_eq!(app.page, Page::Editor);
    let _ = app.edit(Apply);
    assert!(app.work.is_none());
    let _ = app.edit(Move(Point::new(75., 36.)));
    let _ = app.edit(Down);
    let _ = app.edit(Exit);
    let _ = app.edit(Up);
    assert_eq!(app.editor.as_ref().unwrap().count(), 0);
    for p in [Point::new(230., 101.), Point::new(4., 2.)] {
        let _ = app.edit(Move(p));
        let _ = app.edit(Down);
        let _ = app.edit(Up);
    }
    assert_eq!(app.editor.as_ref().unwrap().count(), 1);
    let _ = app.edit(Undo);
    assert_eq!(app.editor.as_ref().unwrap().count(), 0);
    let _ = app.edit(Redo);
    assert_eq!(app.editor.as_ref().unwrap().count(), 1);
    let _ = app.edit(Single(1));
    assert_eq!(app.editor.as_ref().unwrap().count(), 0);
    assert_eq!(app.editor.as_ref().unwrap().size, (30, 72));
    let _ = app.edit(Tool(Pen::Arrow));
    for named in [Named::Enter, Named::ArrowRight, Named::Enter] {
        let _ = app.update(Message::Key(
            app.card.key.id,
            keyboard::Key::Named(named),
            keyboard::Modifiers::SHIFT,
        ));
    }
    assert_eq!(app.editor.as_ref().unwrap().count(), 1);
    let _ = app.edit(Layout(Direction::Horizontal));
    assert_eq!(app.editor.as_ref().unwrap().size, (110, 72));
    assert_eq!(app.editor.as_ref().unwrap().count(), 0);
    let _ = app.edit(Layout(Direction::Vertical));
    assert_eq!(app.editor.as_ref().unwrap().size, (80, 112));
    let _ = app.edit(Cancel);
    assert_eq!(app.page, Page::Main);
    assert!(app.status.is_empty(), "편집 안내가 기본 화면에 남으면 안 됩니다.");
    assert_eq!(app.job.as_ref().unwrap().photos.len(), 2);
}

#[test]
fn late_completion_cannot_replace_the_result_and_source_restoration_requires_confirmation() {
    use crate::domain::composition::{Draft, Layout, Mark, Tool};
    let (_root, mut app) = desktop();
    let now = Instant::now();
    capture_example(&mut app, now, Capture::New {}, 32, 24);
    let _ = app.edit(editor::Command::Open);
    let job = app.job.as_ref().unwrap().clone();
    let draft = Draft {
        job_id: job.id.clone(),
        revision: job.revision,
        layout: Layout::Single,
        photo_ids: vec![job.photos[0].id.clone()],
        marks: vec![Mark { kind: Tool::Mask, x1: 1, y1: 1, x2: 10, y2: 10 }],
    };
    let (ticket, original, plan) = app.book.compose(draft, now).unwrap();
    app.work = Some((ticket, work::Kind::Compose));
    let result = Arc::new(original.composed(&app.root, &plan).unwrap());
    let _ = app.complete_work(ticket + 1, Err(Code::Cancelled));
    assert!(app.editor.is_some() && app.work.is_some());
    let _ = app.complete_work(ticket, Ok(Some(result)));
    let _ = app.complete_work(ticket, Err(Code::Cancelled));
    assert!(app.editor.is_none());
    assert!(app.job.as_ref().unwrap().result.is_some());
    let _ = app.control(Control::ConfirmReveal);
    assert!(app.job.as_ref().unwrap().result.is_some());
    let _ = app.control(Control::Page(Page::Reveal));
    let _ = app.control(Control::ConfirmReveal);
    assert!(app.job.as_ref().unwrap().result.is_none());
    assert_eq!(app.job.as_ref().unwrap().photos[0].id, job.photos[0].id);
    let _ = app.control(Control::Forget);
    assert!(app.job.is_some());
    let _ = app.control(Control::Page(Page::Forget));
    let _ = app.control(Control::Forget);
    assert!(app.jobs.is_empty());
}

#[test]
fn language_and_local_shortcut_persist_without_changing_the_capture() {
    let (_root, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let id = app.job.as_ref().unwrap().id.clone();
    let _ = app.show(Page::Settings);
    for locale in [Locale::English, Locale::Korean] {
        let _ = app.control(Control::Language(locale));
        assert_eq!(app.lang, locale.language());
        let moved = Preferences::load(app.settings_file.as_deref());
        assert_eq!(moved.locale, locale);
    }
    let _ = app.control(Control::Record(Binding::Copy));
    let _ = app.update(Message::Key(
        app.card.key.id,
        keyboard::Key::Character("x".into()),
        keyboard::Modifiers::COMMAND,
    ));
    assert_eq!(app.prefs.copy.key, crate::preferences::Key::Character('X'));
    assert_eq!(app.prefs, Preferences::load(app.settings_file.as_deref()));
    assert_eq!(app.job.as_ref().unwrap().id, id);
    let _ = app.control(Control::ResetKey(Binding::Copy));
    assert_eq!(app.prefs.copy, Preferences::default().copy);
}

#[test]
fn shortcut_recording_cancels_and_conflicts_keep_the_old_binding() {
    let (_root, mut app) = desktop();
    let _ = app.show(Page::Settings);
    let current = app.card.key.id;
    let _ = app.control(Control::Record(Binding::Capture));
    let _ = app.update(menu_key(current, keyboard::key::Named::Escape));
    assert_eq!(app.page, Page::Settings);
    assert!(app.recording.is_none());
    let _ = app.control(Control::Record(Binding::Recent));
    let _ = app.update(Message::Blur(current));
    assert!(app.recording.is_none());
    let _ = app.control(Control::Record(Binding::Recent));
    let _ = app.update(Message::Signal(Signal::Hotkey(Action::Capture)));
    assert_eq!(app.notice, app.lang.duplicate());
    assert_eq!(app.page, Page::Settings);
    let changed = Shortcut { key: crate::preferences::Key::Function(7), ..app.prefs.capture };
    app.binding = Some((Binding::Capture, changed));
    let _ = app.update(Message::Signal(Signal::Rebound(false)));
    assert_eq!(app.prefs, Preferences::default());
    assert_eq!(app.notice, app.lang.busy_key());
    app.binding = Some((Binding::Capture, changed));
    let _ = app.update(Message::Signal(Signal::Rebound(true)));
    assert_eq!(app.prefs.capture, changed);
    assert!(app.keys[0]);
    assert_eq!(app.prefs, Preferences::load(app.settings_file.as_deref()));
}

#[test]
fn tools_require_explicit_archiving_and_hide_the_pin_before_capture() {
    let (_root, mut app) = desktop();
    assert!(!app.prefs.keep_captures);
    capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    let _ = app.show(Page::Tools);
    let _ = app.control(Control::Tool(tools::Action::Keep));
    assert!(Preferences::load(app.settings_file.as_deref()).keep_captures);
    let _ = app.control(Control::Tool(tools::Action::Pin));
    let pin = app.tools.pin.as_ref().unwrap().id;
    let card = app.card.key.id;
    let _ = app.capture(false);
    let ticket = app.work.unwrap().0;
    assert!(app.tools.pin.is_none());
    let _ = app.update(Message::Closed(card));
    assert_eq!(app.capture_after_close, Some(ticket));
    let _ = app.update(Message::Closed(pin));
    assert!(app.capture_after_close.is_none() && app.tools.closing_pin.is_none());
    assert!(app.book.selecting(ticket));
}

#[test]
fn clear_all_requires_confirmation_and_keeps_the_app_usable() {
    let (_root, mut app) = desktop();
    for _ in 0..3 {
        capture_example(&mut app, Instant::now(), Capture::New {}, 32, 18);
    }
    let _ = app.show(Page::History);
    let _ = app.control(Control::Clear);
    assert_eq!(app.jobs.len(), 3);
    let _ = app.control(Control::Page(Page::Clear));
    let _ = app.control(Control::Clear);
    assert!(app.jobs.is_empty() && app.job.is_none() && app.thumbnails.is_empty());
    capture_example(&mut app, Instant::now(), Capture::New {}, 12, 14);
    assert_eq!(app.jobs.len(), 1);
}

#[test]
fn support_startup_and_keyboard_preserve_settings_and_never_start_capture() {
    use support::{Section, Intent};
    use keyboard::{Key, Modifiers, key::Named};
    let (root, mut app) = desktop();
    let file = root.path().join("settings.json");
    assert!(matches!(app.page_for_settings(), Page::Support(Section::Welcome)));
    let _ = app.show(Page::Support(Section::Welcome));
    let _ = app.help_intent(Intent::Locale(crate::preferences::Locale::Korean));
    for (key, mods) in [(Named::Tab, Modifiers::empty()), (Named::Tab, Modifiers::SHIFT)] {
        assert!(app.support_key(&Key::Named(key), mods).is_some());
        assert!(app.focus_label().is_some());
    }
    let _ = app.support_key(&Key::Named(Named::Escape), Modifiers::empty()).unwrap();
    assert!(app.work.is_none() && !app.video.busy());
    assert!(matches!(app.page_for_settings(), Page::Main));
    let mut prefs = Preferences::read(Some(&file)).unwrap().unwrap();
    assert!(prefs.guide_seen && prefs.locale == crate::preferences::Locale::Korean);
    prefs.notes_version = None;
    prefs.save(Some(&file)).unwrap();
    assert!(matches!(app.page_for_settings(), Page::Support(Section::Notes)));
    prefs.notes_version = Some([u32::MAX; 4]);
    prefs.save(Some(&file)).unwrap();
    assert!(matches!(app.page_for_settings(), Page::Main));
    std::fs::write(&file, b"{broken").unwrap();
    assert!(matches!(app.page_for_settings(), Page::Main));
    assert!(app.prefs.save(Some(&file)).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"{broken");
}
