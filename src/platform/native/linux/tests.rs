//! Run only in disposable Xvfb / Weston sessions with private credentials.
use super::*;
use std::time::{Duration, Instant};
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, xtest::ConnectionExt as _, Event},
    wrapper::ConnectionExt as _,
    CURRENT_TIME, NONE,
};

#[test]
#[ignore = "Requires a private Weston session with wl-clipboard and an empty session bus"]
fn isolated_wayland_clipboard_and_missing_portal() {
    assert_eq!(std::env::var("SNAPPERDROP_WAYLAND").as_deref(), Ok("isolated"));
    assert!(wayland());
    let pixels = image::RgbaImage::from_pixel(22, 17, image::Rgba([9, 48, 175, 255]));
    copy_image(pixels.clone()).unwrap();
    // wl-copy forks. The compositor can still be publishing the selection when its parent exits.
    let deadline = Instant::now() + Duration::from_secs(2);
    let bytes = loop {
        let result = Command::new("wl-paste")
            .args(["--type", "image/png", "--no-newline"])
            .output()
            .unwrap();
        if result.status.success() && !result.stdout.is_empty() {
            break result.stdout;
        }
        assert!(
            Instant::now() < deadline,
            "No PNG from wl-paste: {:?}",
            result.status
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(image::load_from_memory(&bytes).unwrap().into_rgba8(), pixels);
    for target in [CaptureTarget::Area, CaptureTarget::Window, CaptureTarget::Screen] {
        assert!(matches!(portal::capture(target), Err(Code::AreaUnavailable)));
    }
}

#[test]
#[ignore = "Moves a synthetic striped window on a private Xvfb display"]
fn isolated_x11_scroll_keeps_each_row_once() {
    assert_eq!(std::env::var("SNAPPERDROP_XVFB").as_deref(), Ok("isolated"));
    assert!(!wayland());
    let (conn, screen) = x11rb::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().unwrap();
    let gc = conn.generate_id().unwrap();
    // Use a backing pixmap so Xvfb can repaint the rows exposed by the outline
    // when they subsequently scroll into view. An unpainted X11 window has
    // undefined pixels in those rows.
    let stripes = conn.generate_id().unwrap();
    conn.create_pixmap(conn.setup().roots[screen].root_depth, stripes, root, 320, 200)
        .unwrap()
        .check()
        .unwrap();
    conn.create_gc(gc, stripes, &CreateGCAux::new())
        .unwrap()
        .check()
        .unwrap();
    for y in 0..200 {
        conn.change_gc(gc, &ChangeGCAux::new().foreground(y as u32))
            .unwrap();
        conn.poly_fill_rectangle(
            stripes,
            gc,
            &[Rectangle {
                x: 0,
                y,
                width: 320,
                height: 1,
            }],
        )
        .unwrap();
    }
    conn.create_window(
        0,
        win,
        root,
        0,
        100,
        320,
        200,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new()
            .override_redirect(1)
            .background_pixmap(stripes),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.map_window(win).unwrap().check().unwrap();
    let input = |kind, detail, x, y| {
        conn.xtest_fake_input(kind, detail, CURRENT_TIME, root, x, y, 0)
            .unwrap()
            .check()
            .unwrap();
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tx.send(selection::record(crate::storage::series::Output::Scroll))
            .unwrap()
    });
    std::thread::sleep(Duration::from_millis(300));
    input(MOTION_NOTIFY_EVENT, 0, 32, 120);
    input(BUTTON_PRESS_EVENT, 1, 0, 0);
    input(MOTION_NOTIFY_EVENT, 0, 152, 180);
    input(BUTTON_RELEASE_EVENT, 1, 0, 0);
    for offset in [25, 48] {
        std::thread::sleep(Duration::from_millis(900));
        conn.configure_window(win, &ConfigureWindowAux::new().y(100 - offset))
            .unwrap()
            .check()
            .unwrap();
    }
    let image = rx.recv_timeout(Duration::from_secs(8)).unwrap().unwrap().unwrap();
    assert_eq!(image.dimensions(), (120, 108));
    for (_, y, pixel) in image.enumerate_pixels() {
        assert_eq!(pixel.0, [0, 0, (20 + y) as u8, 255]);
    }
}

#[test]
#[ignore = "Injects pointer events into a dedicated Xvfb test display"]
fn isolated_x11_capture_clipboard_and_copy_drop() {
    assert_eq!(std::env::var("SNAPPERDROP_XVFB").as_deref(), Ok("isolated"));
    assert!(!wayland());
    let (conn, screen) = x11rb::connect(None).unwrap();
    let root = conn.setup().roots[screen].root;
    let win = conn.generate_id().unwrap();
    conn.create_window(
        0,
        win,
        root,
        0,
        0,
        320,
        200,
        0,
        WindowClass::INPUT_OUTPUT,
        0,
        &CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(0x1483ee),
    )
    .unwrap()
    .check()
    .unwrap();
    conn.map_window(win).unwrap().check().unwrap();
    let input = |kind, detail, x, y| {
        conn.xtest_fake_input(kind, detail, CURRENT_TIME, root, x, y, 0)
            .unwrap()
            .check()
            .unwrap();
    };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(selection::capture(CaptureTarget::Area)).unwrap());
    std::thread::sleep(Duration::from_millis(200));
    input(MOTION_NOTIFY_EVENT, 0, 152, 80);
    input(BUTTON_PRESS_EVENT, 1, 0, 0);
    input(MOTION_NOTIFY_EVENT, 0, 32, 20);
    std::thread::sleep(Duration::from_millis(40));
    input(BUTTON_RELEASE_EVENT, 1, 0, 0);
    let pixels = rx.recv_timeout(Duration::from_secs(3)).unwrap().unwrap();
    assert_eq!(pixels.dimensions(), (120, 60));
    assert!(pixels.pixels().all(|px| px.0 == [20, 131, 238, 255]));
    let clips = tempfile::tempdir().unwrap();
    let output = crate::storage::series::Output::Gif(clips.path().to_owned());
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || tx.send(selection::record(output)).unwrap());
    std::thread::sleep(Duration::from_millis(250));
    input(MOTION_NOTIFY_EVENT, 0, 32, 20);
    input(BUTTON_PRESS_EVENT, 1, 0, 0);
    input(MOTION_NOTIFY_EVENT, 0, 152, 80);
    input(BUTTON_RELEASE_EVENT, 1, 0, 0);
    std::thread::sleep(Duration::from_millis(900));
    conn.unmap_window(win).unwrap().check().unwrap();
    assert!(rx
        .recv_timeout(Duration::from_secs(8))
        .unwrap()
        .unwrap()
        .is_none());
    let clip = clips.path().read_dir().unwrap().next().unwrap().unwrap().path();
    let mut reader = gif::DecodeOptions::new()
        .read_info(std::fs::File::open(clip).unwrap())
        .unwrap();
    let mut ticks = 0u32;
    let mut colors = std::collections::HashSet::new();
    while let Some(frame) = reader.read_next_frame().unwrap() {
        assert_eq!((frame.width, frame.height), (120, 60));
        ticks += u32::from(frame.delay);
        colors.insert(frame.buffer[0]);
    }
    assert_eq!(colors.len(), 2);
    assert!((495..=502).contains(&ticks), "duration in centiseconds: {ticks}");
    conn.map_window(win).unwrap().check().unwrap();
    let click = |target, x, y| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(selection::capture(target)).unwrap());
        std::thread::sleep(Duration::from_millis(200));
        input(MOTION_NOTIFY_EVENT, 0, x, y);
        input(BUTTON_PRESS_EVENT, 1, 0, 0);
        input(BUTTON_RELEASE_EVENT, 1, 0, 0);
        rx.recv_timeout(Duration::from_secs(5)).unwrap()
    };
    let window = click(CaptureTarget::Window, 50, 50).unwrap();
    assert_eq!(window.dimensions(), (320, 200));
    assert!(window.pixels().all(|px| px.0 == [20, 131, 238, 255]));
    assert!(matches!(
        click(CaptureTarget::Window, 400, 250),
        Err(Code::WindowFailed)
    ));
    let desktop = click(CaptureTarget::Screen, 50, 50).unwrap();
    let display = &conn.setup().roots[screen];
    assert_eq!(
        desktop.dimensions(),
        (display.width_in_pixels.into(), display.height_in_pixels.into())
    );
    assert_eq!(desktop.get_pixel(42, 30), window.get_pixel(42, 30));
    let root = tempfile::tempdir().unwrap();
    let store = crate::storage::Store::captured(root.path(), None, pixels).unwrap();
    super::super::copy_image(&store, 0).unwrap();
    let copy = arboard::Clipboard::new().unwrap().get_image().unwrap();
    assert_eq!((copy.width, copy.height), (120, 60));
    assert_eq!(copy.bytes.as_ref(), store.original(0).unwrap().as_raw());
    let atom = |name: &[u8]| conn.intern_atom(false, name).unwrap().reply().unwrap().atom;
    let aware = atom(b"XdndAware");
    let position = atom(b"XdndPosition");
    let drop = atom(b"XdndDrop");
    let selection = atom(b"XdndSelection");
    let accepted = atom(b"XdndStatus");
    let finished = atom(b"XdndFinished");
    let copy = atom(b"XdndActionCopy");
    let uri = atom(b"text/uri-list");
    conn.change_property32(PropMode::REPLACE, win, aware, AtomEnum::ATOM, &[5])
        .unwrap()
        .check()
        .unwrap();
    input(BUTTON_PRESS_EVENT, 1, 0, 0);
    let paths = store.delivery(&[0]).unwrap().0;
    let list = uri_list(&paths);
    let payload = list.clone();
    let worker = std::thread::spawn(move || xdnd::send(&payload).unwrap());
    let end = Instant::now() + Duration::from_secs(4);
    let mut source = NONE;
    let reply = |source, kind, data| {
        let message = ClientMessageEvent::new(32, source, kind, data);
        conn.send_event(false, source, EventMask::NO_EVENT, message)
            .unwrap()
            .check()
            .unwrap();
    };
    loop {
        assert!(Instant::now() < end, "no Xdnd completion");
        match conn.poll_for_event().unwrap() {
            Some(Event::ClientMessage(e)) if e.type_ == position => {
                source = e.data.as_data32()[0];
                reply(source, accepted, [win, 1, 0, 0, copy]);
                std::thread::sleep(Duration::from_millis(50));
                input(BUTTON_RELEASE_EVENT, 1, 0, 0);
            }
            Some(Event::ClientMessage(e)) if e.type_ == drop => {
                conn.convert_selection(win, selection, uri, uri, CURRENT_TIME)
                    .unwrap()
                    .check()
                    .unwrap();
            }
            Some(Event::SelectionNotify(e)) => {
                assert_eq!(e.property, uri);
                let data = conn
                    .get_property(false, win, uri, uri, 0, 4096)
                    .unwrap()
                    .reply()
                    .unwrap();
                assert_eq!(data.value, list);
                reply(source, finished, [win, 1, copy, 0, 0]);
                break;
            }
            _ => std::thread::sleep(Duration::from_millis(4)),
        }
    }
    assert!(matches!(worker.join().unwrap(), Outcome::Dropped));
    assert!(paths[0].is_file());

    // GTK rejects the empty preflight result. Firefox accepts and caches it.
    // Neither gets filenames on hover, both must receive a new offer on release.
    for accept_on_hover in [false, true] {
        let mut source = NONE;
        input(BUTTON_PRESS_EVENT, 1, 0, 0);
        let payload = list.clone();
        let worker = std::thread::spawn(move || xdnd::send(&payload).unwrap());
        let end = Instant::now() + Duration::from_secs(5);
        let mut released = false;
        let mut read_after_release = false;
        loop {
            assert!(Instant::now() < end, "no copy after GTK preflight");
            match conn.poll_for_event().unwrap() {
                Some(Event::ClientMessage(e)) if e.type_ == position => {
                    source = e.data.as_data32()[0];
                    if read_after_release {
                        reply(source, accepted, [win, 1, 0, 0, copy]);
                    } else {
                        conn.convert_selection(win, selection, uri, uri, CURRENT_TIME)
                            .unwrap()
                            .check()
                            .unwrap();
                    }
                }
                Some(Event::SelectionNotify(e)) if !released => {
                    assert_eq!(e.property, NONE);
                    reply(
                        source,
                        accepted,
                        if accept_on_hover {
                            [win, 1, 0, 0, copy]
                        } else {
                            [win, 0, 0, 0, 0]
                        },
                    );
                    input(BUTTON_RELEASE_EVENT, 1, 0, 0);
                    released = true;
                }
                Some(Event::SelectionNotify(e)) => {
                    assert_eq!(e.property, uri);
                    let data = conn
                        .get_property(false, win, uri, uri, 0, 4096)
                        .unwrap()
                        .reply()
                        .unwrap();
                    assert_eq!(data.value, list);
                    read_after_release = true;
                    reply(source, accepted, [win, 0, 0, 0, 0]);
                }
                Some(Event::ClientMessage(e)) if e.type_ == drop => {
                    assert!(read_after_release);
                    reply(source, finished, [win, 1, copy, 0, 0]);
                    break;
                }
                _ => std::thread::sleep(Duration::from_millis(4)),
            }
        }
        assert!(matches!(worker.join().unwrap(), Outcome::Dropped));
    }
}
