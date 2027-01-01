//! Only use XTest on an isolated server with an explicit opt-in and a private cookie.
use super::*;
use crate::storage::video::{self, Options, Session, Stage};
use std::time::{Duration, Instant};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, xtest::ConnectionExt as _},
    CURRENT_TIME,
};

fn isolated() {
    assert_eq!(std::env::var("SNAPPERDROP_XVFB").as_deref(), Ok("isolated"));
    assert!(!wayland());
    assert!(std::env::var("DISPLAY")
        .is_ok_and(|s| s.starts_with(':') && s[1..].parse::<u32>().is_ok_and(|n| n >= 100)));
    assert!(std::env::var_os("XAUTHORITY").is_some());
}

#[test]
#[ignore = "Recording AT-01 and AT-10. Isolated X11 display and local FFmpeg only."]
fn isolated_x11_video_pointer_and_pause() {
    use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
    isolated();
    let (conn, screen) = x11rb::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().unwrap();
    conn.create_window(
        0,
        win,
        root,
        0,
        0,
        480,
        270,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(0x183258),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.map_window(win).unwrap().check().unwrap();
    conn.composite_query_version(0, 4).unwrap().reply().unwrap();
    conn.composite_redirect_window(win, Redirect::AUTOMATIC)
        .unwrap()
        .check()
        .unwrap();
    let input = |kind, key, x, y| {
        conn.xtest_fake_input(kind, key, CURRENT_TIME, root, x, y, 0)
            .unwrap()
            .check()
            .unwrap()
    };
    let motion = |x, y| input(MOTION_NOTIFY_EVENT, 0, x, y);
    let tap = |button| {
        input(BUTTON_PRESS_EVENT, button, 0, 0);
        std::thread::sleep(Duration::from_millis(112));
        input(BUTTON_RELEASE_EVENT, button, 0, 0);
    };
    for (id, target) in [CaptureTarget::Area, CaptureTarget::Window, CaptureTarget::Screen]
        .into_iter()
        .enumerate()
    {
        let out = tempfile::tempdir().unwrap();
        let dir = out.path().to_owned();
        let session = Session::new(
            id as u64,
            Options {
                clicks: true,
                cursor: true,
                ..Default::default()
            },
        );
        let worker = session.clone();
        let (send, recv) = std::sync::mpsc::channel();
        let join = std::thread::spawn(move || {
            let result = selection::video(crate::i18n::Language::English, target, &worker, &dir);
            send.send(result).unwrap();
        });
        std::thread::sleep(Duration::from_millis(350));
        motion(32, 30);
        input(BUTTON_PRESS_EVENT, 1, 0, 0);
        if target == CaptureTarget::Area {
            motion(432, 250);
        }
        input(BUTTON_RELEASE_EVENT, 1, 0, 0);
        let start = Instant::now();
        while session.stage() == Stage::Selecting {
            if let Ok(Err(code)) = recv.try_recv() {
                panic!("picker failed {code:?}");
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(20));
        }
        motion(140, 140);
        assert!(session.change(Stage::Live));
        std::thread::sleep(Duration::from_millis(480));
        tap(1);
        std::thread::sleep(Duration::from_millis(100));
        tap(1);
        std::thread::sleep(Duration::from_millis(450));
        motion(260, 140);
        tap(3);
        std::thread::sleep(Duration::from_millis(400));
        assert!(session.change(Stage::Paused));
        motion(350, 90);
        tap(1);
        std::thread::sleep(Duration::from_millis(250));
        motion(65, 65);
        assert!(session.change(Stage::Live));
        std::thread::sleep(Duration::from_millis(500));
        session.stop();
        let movie = recv.recv_timeout(Duration::from_secs(12)).unwrap().unwrap();
        join.join().unwrap();
        assert!(!movie.interrupted && !movie.sound);
        assert!((2.0..2.6).contains(&movie.duration.as_secs_f64()));
        let green = |p: &image::Rgb<u8>| p[1].saturating_sub(p[0]) > 65 && p[1] > 120;
        let orange = |p: &image::Rgb<u8>| p[0].saturating_sub(p[1]) > 50 && p[0] > 125;
        let sample = |ms| {
            image::load_from_memory(&video::preview(&movie, Duration::from_millis(ms)).unwrap())
                .unwrap()
                .into_rgb8()
        };
        // XTest and the capture worker have independent clocks. Check the pulse
        // interval, including a quiet baseline, rather than a single frame boundary.
        let before = sample(300);
        let last = sample(2190);
        if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
            let name = ["area", "window", "display"][id];
            std::fs::copy(
                &movie.path,
                std::path::Path::new(&path).join(format!("{name}.mp4")),
            )
            .unwrap();
        }
        let baseline = before.pixels().filter(|p| green(p)).count();
        assert!([800, 900, 1000, 1100]
            .iter()
            .any(|&ms| sample(ms).pixels().filter(|p| green(p)).count() > baseline + 20));
        assert!([1400, 1500, 1600, 1650]
            .iter()
            .any(|&ms| sample(ms).pixels().any(orange)));
        assert!(!last.pixels().any(orange));
        // A paused click at (350, 90) must not reappear over the resumed image.
        let resumed = sample(1950);
        let x = 350 - if id == 0 { 32 } else { 0 };
        let y = 90 - if id == 0 { 30 } else { 0 };
        let scale = [640.0 / 400.0, 640.0 / 480.0, 360.0 / 768.0][id];
        let cx = (f64::from(x) * scale) as u32;
        let cy = (f64::from(y) * scale) as u32;
        let radius = (48.0 * scale) as u32;
        assert!(!resumed
            .enumerate_pixels()
            .any(|(x, y, pixel)| { x.abs_diff(cx) <= radius && y.abs_diff(cy) <= radius && green(pixel) }));
    }
}

#[test]
#[ignore = "Requires private Xvfb display, a ready local drop target and a generated video"]
fn isolated_drop_into_local_app() {
    if std::env::var("SNAPPERDROP_DROP_RECEIVER").as_deref() != Ok("ready") {
        return;
    }
    isolated();
    let file =
        std::path::PathBuf::from(std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE").unwrap()).join(
            if std::env::var_os("SNAPPERDROP_WEBM_TEST").is_some() { "area.webm" } else { "area.mp4" }
        );
    assert!(file.is_file());
    let payload = uri_list(&[file]);
    let (conn, screen) = x11rb::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let input = |kind, key, x, y| {
        conn.xtest_fake_input(kind, key, CURRENT_TIME, root, x, y, 0)
            .unwrap()
            .check()
            .unwrap()
    };
    // Press over the empty root, then travel into the receiver's content area.
    input(MOTION_NOTIFY_EVENT, 0, 5, 5);
    input(BUTTON_PRESS_EVENT, 1, 0, 0);
    xdnd::arm();
    let worker = std::thread::spawn(move || xdnd::send(&payload).unwrap());
    for x in (80..720).step_by(25) {
        input(MOTION_NOTIFY_EVENT, 0, x, 420);
        std::thread::sleep(Duration::from_millis(25));
    }
    std::thread::sleep(Duration::from_millis(250));
    input(BUTTON_RELEASE_EVENT, 1, 0, 0);
    let result = worker.join().unwrap();
    assert!(matches!(result, Outcome::Dropped), "drop {result:?}");
}

#[test]
#[ignore = "Requires an isolated Wayland session with an empty session bus"]
fn isolated_wayland_video_never_falls_back_to_desktop() {
    assert_eq!(std::env::var("SNAPPERDROP_WAYLAND").as_deref(), Ok("isolated"));
    assert!(wayland());
    let temp = tempfile::tempdir().unwrap();
    for target in [CaptureTarget::Area, CaptureTarget::Window, CaptureTarget::Screen] {
        let session = Session::new(
            1,
            Options {
                cursor: true,
                ..Default::default()
            },
        );
        let result = selection::video(crate::i18n::Language::English, target, &session, temp.path());
        assert!(
            matches!(result, Err(Code::AreaUnavailable)),
            "unexpected portal response {:?}",
            result.err()
        );
        assert_eq!(session.stage(), Stage::Selecting);
        assert_eq!(temp.path().read_dir().unwrap().count(), 0);
    }
}

#[test]
#[ignore = "Private Xvfb only. Requires tests/gtk-controls.py on the same accessibility bus"]
fn isolated_gtk_shortcut_movie() {
    let Ok(id) = std::env::var("SNAPPERDROP_GTK_FIXTURE") else {
        return;
    };
    isolated();
    let win: u32 = id.parse().unwrap();
    use x11rb::protocol::composite::{ConnectionExt as _, Redirect};
    let (conn, screen) = x11rb::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    assert_eq!(conn.get_input_focus().unwrap().reply().unwrap().focus, win);
    conn.composite_query_version(0, 4).unwrap().reply().unwrap();
    conn.composite_redirect_window(win, Redirect::AUTOMATIC)
        .unwrap()
        .check()
        .unwrap();
    let send = |kind, key, x, y| {
        conn.xtest_fake_input(kind, key, CURRENT_TIME, root, x, y, 0)
            .unwrap()
            .check()
            .unwrap()
    };
    let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
    let out = tempfile::tempdir().unwrap();
    let path = out.path().to_owned();
    let session = Session::new(
        77,
        Options {
            navigation: true,
            ..Default::default()
        },
    );
    let recording = session.clone();
    let worker = std::thread::spawn(move || {
        selection::video(
            crate::i18n::Language::English,
            CaptureTarget::Window,
            &recording,
            &path,
        )
    });
    let start = Instant::now();
    while conn.query_pointer(root).unwrap().reply().unwrap().child != win {
        send(MOTION_NOTIFY_EVENT, 0, 140, 45);
        assert!(start.elapsed() < Duration::from_secs(2));
        wait(20);
    }
    wait(500);
    send(BUTTON_PRESS_EVENT, 1, 0, 0);
    send(BUTTON_RELEASE_EVENT, 1, 0, 0);
    while session.stage() == Stage::Selecting {
        if worker.is_finished() {
            panic!("selection failed {:?}", worker.join().unwrap().err());
        }
        assert!(start.elapsed() < Duration::from_secs(6));
        wait(20);
    }
    assert!(session.change(Stage::Live));
    // Standard Xvfb keyboard map. Only the synthetic GTK window has focus.
    let copy = || {
        assert_eq!(conn.get_input_focus().unwrap().reply().unwrap().focus, win);
        send(KEY_PRESS_EVENT, 37, 0, 0);
        send(KEY_PRESS_EVENT, 54, 0, 0);
        wait(270);
        send(KEY_RELEASE_EVENT, 54, 0, 0);
        send(KEY_RELEASE_EVENT, 37, 0, 0);
    };
    let focus_at = |y| {
        send(MOTION_NOTIFY_EVENT, 0, 140, y);
        send(BUTTON_PRESS_EVENT, 1, 0, 0);
        send(BUTTON_RELEASE_EVENT, 1, 0, 0);
        wait(420);
    };
    wait(750);
    copy();
    wait(220);
    focus_at(135);
    copy();
    wait(260);
    focus_at(225);
    copy();
    wait(300);
    session.stop();
    let movie = worker.join().unwrap().unwrap();
    assert!(!movie.interrupted);
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, std::path::Path::new(&path).join("gtk-keys.mp4")).unwrap();
    }
    let badge = |ms| {
        let bytes = video::preview(&movie, Duration::from_millis(ms)).unwrap();
        let frame = image::load_from_memory(&bytes).unwrap().into_rgb8();
        let (w, h) = frame.dimensions();
        frame
            .enumerate_pixels()
            .filter(|(x, y, p)| {
                x.abs_diff(w / 2) < w / 9
                    && *y > h * 83 / 100
                    && *y < h * 94 / 100
                    && p[0] < 110
                    && p[1] < 115
                    && p[2] < 145
            })
            .count()
    };
    let counts = [badge(400), badge(1030), badge(1930), badge(2920)];
    eprintln!("Badge area dark pixels (before, button, entry, password): {counts:?}");
    assert!(counts[1] > counts[0] + 1000);
    assert!(counts[2] < counts[0] + 500 && counts[3] < counts[0] + 500);
}
