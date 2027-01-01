//! Use a shaped outline instead of reading the desktop while the pointer moves.
use super::Code;
use image::{Rgba, RgbaImage};
use x11rb::{
    connection::Connection,
    image::{Image, PixelLayout},
    protocol::{
        randr::ConnectionExt as _,
        shape::{ConnectionExt as _, SK, SO},
        xproto::*,
        Event,
    },
    rust_connection::RustConnection,
    CURRENT_TIME,
};

fn rect((ax, ay): (i16, i16), (bx, by): (i16, i16)) -> Option<Rectangle> {
    let (width, height) = (ax.abs_diff(bx), ay.abs_diff(by));
    (width != 0 && height != 0 && ax.min(bx) >= 0 && ay.min(by) >= 0).then_some(Rectangle {
        x: ax.min(bx),
        y: ay.min(by),
        width,
        height,
    })
}

fn outline(r: Rectangle) -> [Rectangle; 4] {
    let (w, h) = (r.width.min(2), r.height.min(2));
    [
        Rectangle { height: h, ..r },
        Rectangle { width: w, ..r },
        Rectangle { y: r.y + (r.height - h) as i16, height: h, ..r },
        Rectangle { x: r.x + (r.width - w) as i16, width: w, ..r },
    ]
}

fn unavailable<T>(_: T) -> Code {
    Code::AreaUnavailable
}

pub(super) fn area() -> Result<RgbaImage, Code> {
    let (conn, index) = x11rb::connect(None).map_err(unavailable)?;
    let screen = &conn.setup().roots[index];
    let root = screen.root;
    let layout = || {
        conn.randr_get_screen_resources_current(root)
            .map_err(unavailable)?
            .reply()
            .map(|v| (v.timestamp, v.config_timestamp, v.outputs))
            .map_err(unavailable)
    };
    let before = layout()?;
    let bounds = pick(&conn, screen)?;
    conn.ungrab_keyboard(CURRENT_TIME).map_err(unavailable)?;
    conn.ungrab_pointer(CURRENT_TIME).map_err(unavailable)?;
    if layout()? != before {
        return Err(Code::DisplayChanged);
    }
    let pixels = read(&conn, screen, bounds)?;
    if layout()? != before {
        return Err(Code::DisplayChanged);
    }
    Ok(pixels)
}

fn pick(conn: &RustConnection, screen: &Screen) -> Result<Rectangle, Code> {
    let root = screen.root;
    let overlay = conn.generate_id().map_err(unavailable)?;
    let cursor = conn.generate_id().map_err(unavailable)?;
    let font = conn.generate_id().map_err(unavailable)?;
    conn.open_font(font, b"cursor").map_err(unavailable)?.check().map_err(unavailable)?;
    conn.create_glyph_cursor(cursor, font, font, 34, 35, 0, 0, 0, 65535, 65535, 65535)
        .map_err(unavailable)?
        .check()
        .map_err(unavailable)?;
    conn.create_window(
        screen.root_depth,
        overlay,
        root,
        0,
        0,
        screen.width_in_pixels,
        screen.height_in_pixels,
        0,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
        &CreateWindowAux::new().override_redirect(1).background_pixel(0x00c6a5),
    )
    .map_err(unavailable)?
    .check()
    .map_err(unavailable)?;
    let mask = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::BUTTON1_MOTION;
    // A passive hotkey grab can still be live until the triggering key is released.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    loop {
        let status = conn
            .grab_keyboard(false, root, CURRENT_TIME, GrabMode::ASYNC, GrabMode::ASYNC)
            .map_err(unavailable)?
            .reply()
            .map_err(unavailable)?
            .status;
        if status == GrabStatus::SUCCESS {
            break;
        }
        if status != GrabStatus::ALREADY_GRABBED || std::time::Instant::now() >= deadline {
            return Err(Code::Busy);
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    if conn
        .grab_pointer(false, root, mask, GrabMode::ASYNC, GrabMode::ASYNC, root, cursor, CURRENT_TIME)
        .map_err(unavailable)?
        .reply()
        .map_err(unavailable)?
        .status
        != GrabStatus::SUCCESS
    {
        return Err(Code::Busy);
    }
    // Closing this dedicated connection releases both grabs on every cancellation and error.
    let mut start = None;
    loop {
        match conn.wait_for_event().map_err(unavailable)? {
            Event::ButtonPress(e) if e.detail == 1 => start = Some((e.root_x, e.root_y)),
            Event::ButtonPress(_) | Event::KeyPress(_) => return Err(Code::Cancelled),
            Event::MotionNotify(e) => {
                let Some(origin) = start else { continue };
                let edge = rect(origin, (e.root_x, e.root_y)).map(outline);
                conn.shape_rectangles(
                    SO::SET,
                    SK::BOUNDING,
                    ClipOrdering::UNSORTED,
                    overlay,
                    0,
                    0,
                    edge.as_ref().map_or(&[], |a| a.as_slice()),
                )
                .map_err(unavailable)?;
                if edge.is_some() {
                    conn.map_window(overlay).map_err(unavailable)?;
                }
                conn.flush().map_err(unavailable)?;
            }
            Event::ButtonRelease(e) if e.detail == 1 && start.is_some() => {
                conn.destroy_window(overlay).map_err(unavailable)?.check().map_err(unavailable)?;
                return rect(start.unwrap(), (e.root_x, e.root_y)).ok_or(Code::InvalidSelection);
            }
            Event::Error(_) => return Err(Code::CaptureFailed),
            _ => {}
        }
    }
}

fn read(conn: &RustConnection, screen: &Screen, r: Rectangle) -> Result<RgbaImage, Code> {
    if u64::from(r.width) * u64::from(r.height) > 128 * 1024 * 1024 {
        return Err(Code::InvalidSelection);
    }
    let (raw, visual) =
        Image::get(conn, screen.root, r.x, r.y, r.width, r.height).map_err(|_| Code::CaptureFailed)?;
    let info = screen
        .allowed_depths
        .iter()
        .flat_map(|depth| &depth.visuals)
        .find(|v| v.visual_id == visual && v.class == VisualClass::TRUE_COLOR)
        .ok_or(Code::CaptureFailed)?;
    let layout = PixelLayout::from_visual_type(*info).map_err(|_| Code::CaptureFailed)?;
    Ok(RgbaImage::from_fn(r.width.into(), r.height.into(), |x, y| {
        let (r, g, b) = layout.decode(raw.get_pixel(x as u16, y as u16));
        Rgba([(r >> 8) as u8, (g >> 8) as u8, (b >> 8) as u8, 255])
    }))
}

#[test]
fn reversed_drag_preserves_extent_and_empty_regions_are_rejected() {
    let area = rect((40, 60), (5, 8)).unwrap();
    assert_eq!((area.x, area.y, area.width, area.height), (5, 8, 35, 52));
    let forward = rect((5, 8), (40, 60)).unwrap();
    assert_eq!((forward.x, forward.y, forward.width, forward.height), (5, 8, 35, 52));
    assert!(rect((1, 8), (1, 11)).is_none());
    assert!(rect((-1, 5), (20, 30)).is_none());
}
