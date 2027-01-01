//! Use a shaped outline instead of reading the desktop while the pointer moves.
use super::{CaptureTarget, Code};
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
    // Keep the outline outside the captured pixels. An X11 client without backing
    // storage can leave the overlay's colour in exposed pixels until it repaints.
    let x = r.x - 2;
    let width = r.width + 4;
    [
        Rectangle { x, y: r.y - 2, width, height: 2 },
        Rectangle { x, width: 2, ..r },
        Rectangle { x, y: r.y + r.height as i16, width, height: 2 },
        Rectangle { x: r.x + r.width as i16, width: 2, ..r },
    ]
}

fn unavailable<T>(_: T) -> Code {
    Code::AreaUnavailable
}

pub(super) fn capture(target: CaptureTarget) -> Result<RgbaImage, Code> {
    if target == CaptureTarget::DesktopPicker { return Err(Code::AreaUnavailable); }
    capture_request(target, None)?.ok_or(Code::CaptureFailed)
}

pub(super) fn record(output: crate::storage::series::Output) -> Result<Option<RgbaImage>, Code> {
    capture_request(CaptureTarget::Area, Some(output))
}

fn capture_request(target: CaptureTarget, output: Option<crate::storage::series::Output>) -> Result<Option<RgbaImage>, Code> {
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
    let (source, bounds) = pick(&conn, screen, target)?;
    conn.ungrab_keyboard(CURRENT_TIME).map_err(unavailable)?;
    conn.ungrab_pointer(CURRENT_TIME).map_err(unavailable)?;
    if layout()? != before {
        return Err(Code::DisplayChanged);
    }
    if let Some(output) = output {
        if u64::from(bounds.width) * u64::from(bounds.height) > 9_000_000 {
            return Err(Code::InvalidSelection);
        }
        // Release normal keyboard input. Grab only Escape for the bounded recording.
        let first = conn.setup().min_keycode;
        let map = conn.get_keyboard_mapping(first, conn.setup().max_keycode - first + 1)
            .map_err(unavailable)?.reply().map_err(unavailable)?;
        let escape = map.keysyms.chunks(usize::from(map.keysyms_per_keycode).max(1))
            .position(|group| group.first() == Some(&0xff1b)).ok_or(Code::AreaUnavailable)? as u8 + first;
        conn.grab_key(false,root,ModMask::ANY,escape,GrabMode::ASYNC,GrabMode::ASYNC)
            .map_err(unavailable)?.check().map_err(unavailable)?;
        return crate::storage::series::capture(output, || {
            while let Some(ev) = conn.poll_for_event().map_err(unavailable)? {
                if matches!(ev, Event::KeyPress(k) if k.detail == escape) {
                    return Err(Code::Cancelled);
                }
            }
            if layout()? != before { return Err(Code::DisplayChanged); }
            Ok(())
        }, || {
            if layout()? != before { return Err(Code::DisplayChanged); }
            let pixels = read(&conn, screen, source, bounds)?;
            if layout()? != before { return Err(Code::DisplayChanged); }
            Ok(pixels)
        });
    }
    let pixels = read(&conn, screen, source, bounds)?;
    if layout()? != before { return Err(Code::DisplayChanged); }
    Ok(Some(pixels))
}

fn clicked(
    conn: &RustConnection,
    root: Window,
    target: CaptureTarget,
    event: ButtonReleaseEvent,
) -> Result<(Window, Rectangle), Code> {
    match target {
        CaptureTarget::Window => {
            // Read the selected top-level drawable, never the desktop behind a lost window.
            let window = event.child;
            if window == x11rb::NONE || window == root {
                return Err(Code::WindowFailed);
            }
            let fail = |_| Code::WindowFailed;
            let attrs = conn.get_window_attributes(window).map_err(unavailable)?.reply().map_err(fail)?;
            if attrs.map_state != MapState::VIEWABLE || attrs.class != WindowClass::INPUT_OUTPUT {
                return Err(Code::WindowFailed);
            }
            let geo = conn.get_geometry(window).map_err(unavailable)?.reply().map_err(fail)?;
            Ok((window, Rectangle { x: 0, y: 0, width: geo.width, height: geo.height }))
        }
        CaptureTarget::Screen => {
            let reply = conn.randr_get_monitors(root, true).map_err(unavailable)?.reply().map_err(unavailable)?;
            let within = |p: i16, start: i16, size: u16| p >= start && p.abs_diff(start) < size;
            let m = reply.monitors.iter().find(|m| {
                within(event.root_x, m.x, m.width) && within(event.root_y, m.y, m.height)
            }).ok_or(Code::DisplayChanged)?;
            Ok((root, Rectangle { x: m.x, y: m.y, width: m.width, height: m.height }))
        }
        CaptureTarget::Area | CaptureTarget::DesktopPicker => Err(Code::InvalidSelection),
    }
}

fn pick(conn: &RustConnection, screen: &Screen, target: CaptureTarget) -> Result<(Window, Rectangle), Code> {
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
        &CreateWindowAux::new().override_redirect(1).save_under(1).background_pixel(0x00c6a5),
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
            Event::MotionNotify(e) if target == CaptureTarget::Area => {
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
                if target != CaptureTarget::Area {
                    return clicked(conn, root, target, e);
                }
                let bounds = rect(start.unwrap(), (e.root_x, e.root_y)).ok_or(Code::InvalidSelection)?;
                // Expose events from earlier drag positions can require a repaint.
                std::thread::sleep(std::time::Duration::from_millis(20));
                return Ok((root, bounds));
            }
            Event::Error(_) => return Err(Code::CaptureFailed),
            _ => {}
        }
    }
}

pub(crate) fn video(lang:crate::i18n::Language,target:CaptureTarget,session:&crate::storage::video::Session,dir:&std::path::Path)->Result<std::sync::Arc<crate::storage::video::Movie>,Code>{
    use x11rb::protocol::composite::ConnectionExt as _;
    if super::wayland(){return super::portal::video(lang,target,session,dir);}
    let (conn,index)=x11rb::connect(None).map_err(unavailable)?;
    let screen=&conn.setup().roots[index];
    let root=screen.root;
    let layout=||conn.randr_get_screen_resources_current(root).map_err(unavailable)?.reply().map(|v|(v.timestamp,v.config_timestamp,v.outputs)).map_err(unavailable);
    let before=layout()?;
    let (source,bounds)=pick(&conn,screen,target)?;
    conn.ungrab_keyboard(CURRENT_TIME).map_err(unavailable)?;
    conn.ungrab_pointer(CURRENT_TIME).map_err(unavailable)?;
    conn.flush().map_err(unavailable)?;
    if u64::from(bounds.width)*u64::from(bounds.height)>9_000_000{return Err(Code::InvalidSelection);}
    if target==CaptureTarget::Area{
        let monitors=conn.randr_get_monitors(root,true).map_err(unavailable)?.reply().map_err(unavailable)?;
        if !monitors.monitors.iter().any(|m|bounds.x>=m.x&&bounds.y>=m.y&&i32::from(bounds.x)+i32::from(bounds.width)<=i32::from(m.x)+i32::from(m.width)
            &&i32::from(bounds.y)+i32::from(bounds.height)<=i32::from(m.y)+i32::from(m.height)){return Err(Code::InvalidSelection);}
    }
    let (drawable,visual)=if target==CaptureTarget::Window{
        conn.composite_query_version(0,4).map_err(unavailable)?.reply().map_err(unavailable)?;
        let attrs=conn.get_window_attributes(source).map_err(unavailable)?.reply().map_err(unavailable)?;
        let pixmap=conn.generate_id().map_err(unavailable)?;
        conn.composite_name_window_pixmap(source,pixmap).map_err(unavailable)?.check().map_err(unavailable)?;
        conn.change_window_attributes(source,&ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY)).map_err(unavailable)?.check().map_err(unavailable)?;
        (pixmap,Some(attrs.visual))
    }else{(source,None)};
    use crate::storage::video::effects::{Overlay,Pointer};
    let mut overlay=Overlay::default();
    session.capture(dir,|live|{
        if before!=layout()?{return Err(Code::DisplayChanged);}
        while let Some(event)=conn.poll_for_event().map_err(unavailable)?{
            match event{
                Event::DestroyNotify(_)|Event::UnmapNotify(_)|Event::ReparentNotify(_)=>return Err(Code::WindowFailed),
                Event::ConfigureNotify(ev) if (ev.width,ev.height)!=(bounds.width,bounds.height)=>return Err(Code::WindowFailed),
                _=>{}
            }
        }
        if !live{overlay=Overlay::default();return Ok(None);}
        let mut frame=read_visual(&conn,screen,drawable,bounds,visual)?;
        if before!=layout()?{return Err(Code::DisplayChanged);}
        if session.options.clicks || session.options.cursor {
            let p=conn.query_pointer(source).map_err(unavailable)?.reply().map_err(unavailable)?;
            let inside=p.same_screen && (source==root || conn.query_pointer(root).map_err(unavailable)?.reply().map_err(unavailable)?.child==source);
            let pointer=inside.then_some(Pointer{
                x:i32::from(p.win_x)-i32::from(bounds.x),
                y:i32::from(p.win_y)-i32::from(bounds.y),
                left:p.mask.contains(KeyButMask::BUTTON1),
                right:p.mask.contains(KeyButMask::BUTTON3),
            });
            overlay.draw(&mut frame,&session.options,session.elapsed(),pointer,None);
        }
        Ok(Some(frame))
    })
}

fn read(conn: &RustConnection, screen: &Screen, source: Window, r: Rectangle) -> Result<RgbaImage, Code> {
    read_visual(conn,screen,source,r,None)
}
fn read_visual(conn: &RustConnection, screen: &Screen, source: Window, r: Rectangle,override_visual:Option<Visualid>) -> Result<RgbaImage, Code> {
    if u64::from(r.width) * u64::from(r.height) > 128 * 1024 * 1024 {
        return Err(Code::InvalidSelection);
    }
    let (raw, visual) =
        Image::get(conn, source, r.x, r.y, r.width, r.height).map_err(|_| Code::CaptureFailed)?;
    let info = screen
        .allowed_depths
        .iter()
        .flat_map(|depth| &depth.visuals)
        .find(|v| v.visual_id == override_visual.unwrap_or(visual) && v.class == VisualClass::TRUE_COLOR)
        .ok_or(Code::CaptureFailed)?;
    // Avoid decoding 32-bit XRGB through a variable-depth pixel accessor for every
    // pixel of every frame. Keep the generic branch for uncommon visuals and stride.
    if raw.bits_per_pixel()==x11rb::image::BitsPerPixel::B32
        && raw.byte_order()==x11rb::image::ImageOrder::LsbFirst
        && (info.red_mask,info.green_mask,info.blue_mask)==(0xff0000,0xff00,0xff)
        && raw.data().len()==usize::from(r.width)*usize::from(r.height)*4 {
        let mut pixels=raw.data().to_vec();
        for p in pixels.chunks_exact_mut(4){
            let [b,g,r,_]=[p[0],p[1],p[2],p[3]];
            p.copy_from_slice(&[r,g,b,255]);
        }
        return RgbaImage::from_raw(r.width.into(),r.height.into(),pixels).ok_or(Code::CaptureFailed);
    }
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
    for r in [forward, rect((0, 0), (1, 1)).unwrap(), rect((0, 0), (32767, 32767)).unwrap()] {
        for edge in outline(r) {
            assert!(i32::from(edge.x) + i32::from(edge.width) <= i32::from(r.x)
                || i32::from(edge.y) + i32::from(edge.height) <= i32::from(r.y)
                || edge.x >= r.x + r.width as i16
                || edge.y >= r.y + r.height as i16);
        }
    }
}
