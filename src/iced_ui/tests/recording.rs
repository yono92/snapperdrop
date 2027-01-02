use super::super::video::{Event, Intent};
use super::*;
use crate::storage::video::{Options, Rate, Session, Stage};

#[cfg(feature = "card-preview")]
#[test]
#[ignore = "Synthetic timeline only. Requires a compatible local FFmpeg."]
fn video_timeline_keyboard_and_reader_ranges_follow_selected_clip() {
    use crate::storage::video as media;
    for lang in [Language::English, Language::Korean] {
        let (root, mut app) = desktop();
        app.lang = lang;
        let _ = app.show(Page::Video);
        let session = Session::new(23, Options::default());
        app.video.session = Some(session.clone());
        assert!(session.change(Stage::Ready));
        assert!(session.change(Stage::Live));
        session.stop();
        let movie = media::example(root.path());
        let _ = app.update(Message::Video(Event::Done(23, Ok(movie))));
        assert_eq!(app.video.end, 3000);
        for (name, key, modifiers) in [
            (lang.video_from(), keyboard::key::Named::ArrowRight, keyboard::Modifiers::empty()),
            (lang.video_to(), keyboard::key::Named::ArrowLeft, keyboard::Modifiers::SHIFT),
            (lang.video_seek(), keyboard::key::Named::ArrowRight, keyboard::Modifiers::SHIFT),
        ] {
            app.help.focus = Some(app.help_choices().iter().position(|(label, _)| *label == name).unwrap());
            let _ = app.support_key(&keyboard::Key::Named(key), modifiers).unwrap();
            assert!(app.focus_label().unwrap().contains(name));
        }
        assert_eq!((app.video.start, app.video.end, app.video.seek), (100, 2000, 1000));
        #[cfg(target_os = "linux")]
        accessibility::assert_editor_tree(&app);
        let _ = app.adjust_time(&Control::Video(Intent::From(100)), 5_000).unwrap();
        assert_eq!(app.video.start, 1999);
        let _ = app.adjust_time(&Control::Video(Intent::To(2000)), -5_000).unwrap();
        assert_eq!(app.video.end, 2000);
    }
}

#[test]
fn keyboard_trim_limits_do_not_allow_an_empty_or_inverted_clip() {
    use Intent::*;
    let mut state = super::super::video::State::default();
    state.start = 100;
    state.end = 400;
    state.seek = 1000;
    assert_eq!(state.time_range(From(0), 1000), Some((100, 0, 399)));
    assert_eq!(state.time_range(To(0), 1000), Some((400, 101, 1000)));
    assert_eq!(state.time_range(Seek(0), 1000), Some((999, 0, 999)));
    assert_eq!(state.time_range(Play, 1000), None);
    assert_eq!(state.time_range(To(0), 0), None);
    state.start = state.end;
    assert_eq!(state.time_range(From(0), 1000), None);
}

#[test]
fn video_shortcuts_start_disabled_and_cannot_conflict_with_photos() {
    let p = Preferences::default();
    assert_eq!(p.global()[2..], [Shortcut::NONE; 2]);
    assert!(p.changed(Binding::Video, p.recent).is_none());
    let trigger = Shortcut {
        key: crate::preferences::Key::Function(8),
        ..p.capture
    };
    let next = p.changed(Binding::Video, trigger).unwrap();
    assert!(next.changed(Binding::Pause, trigger).is_none());
    assert!(next.changed(Binding::Capture, trigger).is_none());
    assert_eq!(next.changed(Binding::Video, Shortcut::NONE).unwrap(), p);
}

#[test]
fn video_excludes_pending_capture_reentry_and_recovers_photo_group() {
    let (_dir, mut app) = desktop();
    capture_example(&mut app, Instant::now(), Capture::New {}, 48, 32);
    let job = app.job.as_ref().unwrap().id.clone();
    let _ = app.video_intent(Intent::Open);
    let _ = app.video_intent(Intent::Rate(Rate::High));
    assert_eq!(
        Preferences::load(app.settings_file.as_deref()).video_fps,
        Rate::High
    );
    let id = app.book.begin_capture(Capture::New {}, Instant::now()).unwrap();
    app.work = Some((id, work::Kind::Capture));
    let session = Session::new(id, Options::default());
    app.video.session = Some(session.clone());
    session.change(Stage::Ready);
    let _ = app.update(Message::Tick);
    assert_eq!(app.page, Page::Video);
    session.change(Stage::Live);
    let _ = app.handle_signal(Signal::Hotkey(Action::Capture));
    assert!(app.work.is_none());
    assert!(app.deferred.is_none());
    let _ = app.handle_signal(Signal::Video(true));
    assert_eq!(session.stage(), Stage::Paused);
    let _ = app.video_event(Event::Done(id + 1, Err(Code::Cancelled)));
    assert!(app.video.busy());
    let _ = app.close();
    assert!(app.video.confirm);
    let _ = app.video_intent(Intent::Continue);
    assert_eq!(session.stage(), Stage::Paused);
    let _ = app.handle_signal(Signal::Video(false));
    assert_eq!(session.stage(), Stage::Saving);
    let _ = app.video_event(Event::Done(id, Err(Code::StorageFailed)));
    assert!(!app.video.busy());
    assert_eq!(app.job.as_ref().unwrap().id, job);
}

#[test]
fn styles_persist_but_recording_consent_is_per_session() {
    let (_temp, mut app) = desktop();
    let _ = app.video_intent(Intent::Open);
    let style = crate::storage::video::effects::Style {
        size: Rate::High,
        tint: Rate::Low,
        opacity: Rate::Low,
        anchor: Rate::High,
        duration: Rate::Low,
    };
    for intent in [
        Intent::Clicks,
        Intent::Cursor,
        Intent::Navigation,
        Intent::Effects,
        Intent::Style(style),
    ] {
        let _ = app.video_intent(intent);
    }
    assert!(app.video.cursor && app.video.clicks && app.video.navigation);
    assert_eq!(Preferences::load(app.settings_file.as_deref()).video_style, style);
    let _ = app.show(Page::Main);
    assert!(!app.video.cursor && !app.video.clicks && !app.video.navigation && !app.video.effects);
    assert_eq!(app.prefs.video_style, style);
}
