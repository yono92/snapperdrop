//! 표시와 클릭 판정은 동일한 논리 좌표표를 사용한다. 표시 층은 입력을 받지 않는다.
use super::{
    picker::{BoxPx, Button, Mode, Pt},
    Bounds,
};
use crate::i18n::Language;
use windows_sys::{
    core::w,
    Win32::{Foundation::RECT, Graphics::Gdi::*},
};

pub(super) const CLEAR: u32 = 0x00ff00ff;
const STROKE: i32 = 4;
const WIDTH: i32 = 332;
const HEIGHT: i32 = 76;
const ITEMS: [(i32, i32, Button); 4] = [
    (7, 79, Button::Select(Mode::Area)),
    (83, 177, Button::Select(Mode::Window)),
    (181, 283, Button::Select(Mode::Monitor)),
    (287, 325, Button::Close),
];
fn color(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
fn scaled(v: i32, s: f64) -> i32 {
    (v as f64 * s).round() as i32
}

#[derive(Clone, Copy)]
pub(super) struct Panel {
    pub rect: BoxPx,
}
impl Panel {
    pub fn new(b: Bounds, scale: f64) -> Self {
        let scale = scale.min(b.width as f64 / WIDTH as f64).min(b.height as f64 / (HEIGHT + 20) as f64);
        let width = scaled(WIDTH, scale);
        let left = b.x + (b.width as i32 - width) / 2;
        let top = b.y + scaled(18, scale);
        Self { rect: BoxPx { left, top, right: left + width, bottom: top + scaled(HEIGHT, scale) } }
    }
    pub fn hit(self, p: Pt) -> Option<Button> {
        if !self.rect.contains(p) {
            return None;
        }
        let x = p.x - self.rect.left;
        let y = p.y - self.rect.top;
        let s = (self.rect.right - self.rect.left) as f64 / WIDTH as f64;
        if (scaled(7, s)..scaled(44, s)).contains(&y) {
            for (l, r, b) in ITEMS {
                if (scaled(l, s)..scaled(r, s)).contains(&x) {
                    return Some(b);
                }
            }
        }
        Some(Button::Padding)
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Scene {
    pub lang: Language,
    pub mode: Mode,
    pub highlight: Option<BoxPx>,
    pub hover: Option<(usize, Button)>,
    pub toolbar: bool,
}

impl Scene {
    pub fn hover_on(self, index: usize) -> Option<Button> {
        self.hover.filter(|(i, _)| *i == index).map(|(_, button)| button)
    }
}

// 화면 좌표에서 움직인 변을 찾은 뒤에만 모니터별로 자른다.
// 먼저 자르면 두 화면에 걸친 창의 경계에 가짜 테두리가 생긴다.
pub(super) fn shade_changes(
    screen: Bounds,
    before: Option<BoxPx>,
    after: Option<BoxPx>,
    mut invalidate: impl FnMut(RECT),
) {
    let monitor = BoxPx::screen(screen);
    let mut emit = |r: BoxPx| {
        if let Some(part) = r.intersection(monitor) {
            invalidate(RECT {
                left: part.left - screen.x,
                top: part.top - screen.y,
                right: part.right - screen.x,
                bottom: part.bottom - screen.y,
            });
        }
    };
    let visible = |r: &BoxPx| r.intersection(monitor).is_some();
    let (old, new) = (before.filter(visible), after.filter(visible));
    if old == new {
        return;
    }
    let Some((a, b)) = old.zip(new).filter(|(a, b)| a.intersection(*b).is_some()) else {
        // 선택 시작·해제, 기준점을 넘어간 드래그, 서로 떨어진 두 창.
        for r in old.into_iter().chain(new) {
            emit(r);
        }
        return;
    };

    // 테두리는 사각형 안쪽으로 그려지므로 이동 거리와 이전·새 테두리 폭을 포함한다.
    let stroke = STROKE;
    let outer = BoxPx {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    };
    if a.left != b.left {
        emit(BoxPx { right: a.left.max(b.left).saturating_add(stroke).min(outer.right), ..outer });
    }
    if a.right != b.right {
        emit(BoxPx { left: a.right.min(b.right).saturating_sub(stroke).max(outer.left), ..outer });
    }
    if a.top != b.top {
        emit(BoxPx { bottom: a.top.max(b.top).saturating_add(stroke).min(outer.bottom), ..outer });
    }
    if a.bottom != b.bottom {
        emit(BoxPx { top: a.bottom.min(b.bottom).saturating_sub(stroke).max(outer.top), ..outer });
    }
}

// SAFETY: 모든 GDI 객체를 이전 객체로 되돌린 뒤 소유한 객체만 삭제한다.
unsafe fn label(dc: HDC, mut r: RECT, text: &str, px: i32, weight: i32, ink: u32) {
    unsafe {
        let font = CreateFontW(
            -px,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            OUT_DEFAULT_PRECIS.into(),
            CLIP_DEFAULT_PRECIS.into(),
            ANTIALIASED_QUALITY.into(),
            DEFAULT_PITCH.into(),
            w!("Malgun Gothic"),
        );
        let old = if !font.is_null() { SelectObject(dc, font) } else { std::ptr::null_mut() };
        SetTextColor(dc, color(ink));
        let bytes: Vec<_> = text.encode_utf16().collect();
        #[cfg(test)]
        {
            let mut measured = windows_sys::Win32::Foundation::SIZE::default();
            assert_ne!(GetTextExtentPoint32W(dc, bytes.as_ptr(), bytes.len() as i32, &mut measured), 0);
            assert!(
                measured.cx <= r.right - r.left && measured.cy <= r.bottom - r.top,
                "문구가 표시 영역을 넘습니다. {text} ({} × {} / {} × {})",
                measured.cx,
                measured.cy,
                r.right - r.left,
                r.bottom - r.top
            );
        }
        DrawTextW(
            dc,
            bytes.as_ptr(),
            bytes.len() as i32,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        if !font.is_null() {
            SelectObject(dc, old);
            DeleteObject(font);
        }
    }
}

unsafe fn icon(dc: HDC, button: Button, x: i32, s: f64, ink: u32) {
    let paths: &[&[(i32, i32)]] = match button {
        Button::Select(Mode::Area) => &[
            &[(0, 6), (0, 0), (6, 0)],
            &[(10, 0), (16, 0), (16, 6)],
            &[(0, 10), (0, 16), (6, 16)],
            &[(10, 16), (16, 16), (16, 10)],
        ],
        Button::Select(Mode::Window) => &[&[(0, 1), (16, 1), (16, 15), (0, 15), (0, 1)], &[(0, 5), (16, 5)]],
        Button::Select(Mode::Monitor) => {
            &[&[(0, 0), (16, 0), (16, 12), (0, 12), (0, 0)], &[(8, 12), (8, 16)], &[(4, 16), (12, 16)]]
        }
        Button::Close => &[&[(2, 2), (14, 14)], &[(14, 2), (2, 14)]],
        _ => return,
    };
    // SAFETY: 같은 DC에서 선을 그리고 생성한 펜을 해제한다.
    unsafe {
        let pen = CreatePen(PS_SOLID, scaled(2, s).max(1), color(ink));
        if pen.is_null() {
            return;
        }
        let old = SelectObject(dc, pen);
        for path in paths {
            for (i, (a, b)) in path.iter().enumerate() {
                let (dx, dy) = (scaled(x + a, s), scaled(17 + b, s));
                if i == 0 {
                    MoveToEx(dc, dx, dy, std::ptr::null_mut());
                } else {
                    LineTo(dc, dx, dy);
                }
            }
        }
        SelectObject(dc, old);
        DeleteObject(pen);
    }
}

pub(super) unsafe fn toolbar(dc: HDC, r: RECT, mode: Mode, hover: Option<Button>, lang: Language) {
    let scale = (r.right - r.left) as f64 / WIDTH as f64;
    let u = |n| scaled(n, scale);
    // SAFETY: 호출한 WM_PAINT에서만 유효한 DC를 사용한다.
    unsafe {
        let saved = SaveDC(dc);
        let brush = GetStockObject(DC_BRUSH);
        SelectObject(dc, brush);
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetBkMode(dc, TRANSPARENT as i32);
        SetDCBrushColor(dc, CLEAR);
        FillRect(dc, &r, brush);
        SetDCBrushColor(dc, color(0x102e2c));
        RoundRect(dc, 0, 0, r.right, r.bottom, u(25), u(25));
        for (l, r, button) in ITEMS {
            let text = match button {
                Button::Select(Mode::Area) => lang.area(),
                Button::Select(Mode::Window) => lang.window(),
                Button::Select(Mode::Monitor) => lang.screen(),
                _ => "",
            };
            let active = button == Button::Select(mode);
            if active || hover == Some(button) {
                let bg = if active {
                    0x9ce8c9
                } else if button == Button::Close {
                    0x924148
                } else {
                    0x29514d
                };
                SetDCBrushColor(dc, color(bg));
                RoundRect(dc, u(l), u(7), u(r), u(44), u(16), u(16));
            }
            let ink = if active { 0x103f3a } else { 0xf6fffc };
            let offset = match button {
                Button::Close => 11,
                Button::Select(Mode::Window) => 7,
                Button::Select(Mode::Monitor) => 6,
                _ => 9,
            };
            icon(dc, button, l + offset, scale, ink);
            if !text.is_empty() {
                label(
                    dc,
                    RECT { left: u(l + offset + 21), right: u(r - offset + 3), top: u(6), bottom: u(44) },
                    text,
                    u(14),
                    600,
                    ink,
                );
            }
        }
        let hint = match mode {
            Mode::Area => lang.area_hint(),
            Mode::Window => lang.window_hint(),
            Mode::Monitor => lang.screen_hint(),
        };
        label(dc, RECT { left: 0, top: u(45), right: r.right, bottom: u(71) }, hint, u(13), 400, 0xc1dfd8);
        if saved != 0 {
            RestoreDC(dc, saved);
        }
    }
}

pub(super) unsafe fn shade(dc: HDC, dirty: RECT, origin: RECT, highlight: Option<BoxPx>) {
    // SAFETY: BeginPaint가 설정한 클립 영역 안에서만 배경과 실제 선택 테두리를 그린다.
    unsafe {
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, color(0x0c1d1b));
        FillRect(dc, &dirty, brush);
        if let Some(b) = highlight {
            let mut bounds = RECT {
                left: b.left - origin.left,
                right: b.right - origin.left,
                top: b.top - origin.top,
                bottom: b.bottom - origin.top,
            };
            if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                return;
            }
            // Clip each nested fill before handing it to GDI. Adjacent strokes of
            // the same colour share one brush change. The inner fill is the colour key.
            for (ink, inset) in [(color(0x022920), 1), (color(0x69ffbc), STROKE - 1), (CLEAR, 0)] {
                let area = RECT {
                    left: bounds.left.max(dirty.left),
                    top: bounds.top.max(dirty.top),
                    right: bounds.right.min(dirty.right),
                    bottom: bounds.bottom.min(dirty.bottom),
                };
                if area.right <= area.left || area.bottom <= area.top {
                    break;
                }
                SetDCBrushColor(dc, ink);
                FillRect(dc, &area, brush);
                InflateRect(&mut bounds, -inset, -inset);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr::null_mut;

    fn with_bitmap(w: i32, h: i32, render: impl FnOnce(HDC, *const u8)) {
        // SAFETY: 화면과 연결하지 않은 시험용 비트맵을 콜백이 끝날 때까지 유지한다.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let mut info = BITMAPINFO::default();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut bits = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            assert!(!bitmap.is_null() && !bits.is_null());
            let old = SelectObject(dc, bitmap);
            render(dc, bits.cast());
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
        }
    }

    #[test]
    #[ignore = "Measure synthetic two-display selection updates with GDI"]
    fn profile_dual_screen_drag() {
        for (w, h) in [(2560, 1440), (3840, 2160)] {
            let mut frames = vec![std::time::Duration::ZERO; 256];
            for x in [-w, 0] {
                let screen = Bounds { x, y: 0, width: w as u32, height: h as u32 };
                let origin = RECT { left: x, top: 0, right: x + w, bottom: h };
                let client = RECT { left: 0, top: 0, right: w, bottom: h };
                let selection = |n: i32| Some(BoxPx::between(
                    Pt { x: -w / 2, y: 100 }, Pt { x: (n - 128) * 6, y: 200 + n * 4 }
                ));
                // SAFETY: each memory DC is owned by with_bitmap for this call only.
                with_bitmap(w, h, |dc, bits| unsafe {
                    shade(dc, client, origin, selection(0));
                    assert_ne!(GdiFlush(), 0);
                    for (i, elapsed) in frames.iter_mut().enumerate() {
                        let n = i as i32;
                        let start = std::time::Instant::now();
                        shade_changes(screen, selection(n), selection(n + 1), |r| {
                            shade(dc, r, origin, selection(n + 1));
                        });
                        assert_ne!(GdiFlush(), 0);
                        *elapsed += start.elapsed();
                    }
                    let pixels = || std::slice::from_raw_parts(bits, (w * h * 4) as usize);
                    let partial = pixels().to_vec();
                    shade(dc, client, origin, selection(frames.len() as i32));
                    assert_ne!(GdiFlush(), 0);
                    assert!(partial == pixels());
                });
            }
            frames.sort_unstable();
            eprintln!("2 x {w}x{h}, GDI only, median {:?}, p95 {:?}", frames[128], frames[243]);
        }
    }

    #[test]
    fn render_each_mode_on_a_memory_bitmap() {
        let w = WIDTH * 2;
        let h = HEIGHT * 2;
        // SAFETY: GDI 작업이 완료된 뒤 할당한 비트맵 범위만 읽는다.
        with_bitmap(w, h, |dc, bits| unsafe {
            let mut preview = image::RgbImage::new(w as u32, 3 * h as u32);
            for (i, mode) in [Mode::Area, Mode::Window, Mode::Monitor].into_iter().enumerate() {
                for lang in [Language::English, Language::Korean] {
                    for scale in [1., 1.25, 1.5, 2.] {
                        toolbar(
                            dc,
                            RECT {
                                left: 0,
                                top: 0,
                                right: scaled(WIDTH, scale),
                                bottom: scaled(HEIGHT, scale),
                            },
                            mode,
                            None,
                            lang,
                        );
                    }
                }
                GdiFlush();
                for (index, (l, r, _)) in ITEMS.iter().enumerate().take(3) {
                    // Sample the bottom padding, away from each icon and translated label.
                    let pixel = GetPixel(dc, l + r, 80);
                    assert_eq!(pixel == color(0x9ce8c9), index == i);
                }
                for (j, pixel) in
                    std::slice::from_raw_parts(bits, (w * h * 4) as usize).chunks_exact(4).enumerate()
                {
                    let rgb = if pixel[..3] == [255, 0, 255] {
                        [231, 238, 236]
                    } else {
                        [pixel[2], pixel[1], pixel[0]]
                    };
                    preview.put_pixel(
                        j as u32 % w as u32,
                        j as u32 / w as u32 + i as u32 * h as u32,
                        image::Rgb(rgb),
                    );
                }
            }
            if std::env::var_os("SNAPPER_TEST_TOOLBAR").is_some() {
                let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("artifacts/008-windows");
                std::fs::create_dir_all(&dir).unwrap();
                preview.save(dir.join("toolbar-ko.png")).unwrap();
            }
        });
    }

    #[test]
    fn drag_only_updates_moving_edges_on_the_active_monitor() {
        let left = Bounds { x: -2560, y: -180, width: 2560, height: 1440 };
        let right = Bounds { x: 0, y: 0, width: 3840, height: 2160 };
        let old = BoxPx { left: -2400, top: -80, right: -400, bottom: 920 };
        let new = BoxPx { right: -394, bottom: 924, ..old };
        let mut rects = Vec::new();
        shade_changes(left, Some(old), Some(new), |r| rects.push((r.left, r.top, r.right, r.bottom)));
        assert_eq!(rects, [(2156, 100, 2166, 1104), (160, 1096, 2166, 1104)]);
        shade_changes(right, Some(old), Some(new), |_| panic!("inactive monitor"));
        shade_changes(left, Some(new), Some(new), |_| panic!("stationary selection"));
        let line = BoxPx { right: old.left, ..old };
        shade_changes(left, None, Some(line), |_| panic!("empty selection"));
    }

    #[test]
    fn partial_shade_matches_full_repaint_across_monitors_and_reversals() {
        let left = Bounds { x: -96, y: -16, width: 96, height: 80 };
        let right = Bounds { x: 0, y: 0, ..left };
        let drag = |x, y| Some(BoxPx::between(Pt { x: -44, y: 26 }, Pt { x, y }));
        let states = [
            None,
            drag(-44, 26),
            drag(-45, 27),
            drag(-95, 63),
            drag(-96, 64),
            drag(-80, 46),
            drag(-32, 48),
            drag(-16, 48),
            drag(-16, 26),
            drag(-40, 23),
            drag(-37, 18),
            drag(-9, -12),
            drag(-88, -16),
            drag(-87, -15),
            None,
            Some(BoxPx::screen(left)),
            Some(BoxPx::screen(right)),
            drag(46, 74),
            drag(52, 73),
            drag(4, -16),
            drag(-4, -16),
            None,
        ];
        for screen in [left, right] {
            let (w, h) = (screen.width as i32, screen.height as i32);
            let client = RECT { left: 0, top: 0, right: w, bottom: h };
            let origin = RECT { left: screen.x, top: screen.y, right: screen.x + w, bottom: screen.y + h };
            // SAFETY: 두 방식 모두 같은 메모리 비트맵에서 GdiFlush 뒤에만 픽셀을 읽는다.
            with_bitmap(w, h, |dc, bits| unsafe {
                let pixels = || {
                    assert_ne!(GdiFlush(), 0);
                    std::slice::from_raw_parts(bits, (w * h * 4) as usize).to_vec()
                };
                shade(dc, client, origin, None);
                for pair in states.windows(2) {
                    let region = CreateRectRgn(0, 0, 0, 0);
                    assert!(!region.is_null());
                    shade_changes(screen, pair[0], pair[1], |r| {
                        let part = CreateRectRgnIndirect(&r);
                        assert!(CombineRgn(region, region, part, RGN_OR) > 0);
                        DeleteObject(part);
                    });
                    let mut dirty = RECT::default();
                    if GetRgnBox(region, &mut dirty) != NULLREGION {
                        assert!(SelectClipRgn(dc, region) > 0);
                        shade(dc, dirty, origin, pair[1]);
                        SelectClipRgn(dc, null_mut());
                    }
                    DeleteObject(region);
                    let partial = pixels();
                    shade(dc, client, origin, pair[1]);
                    assert!(partial == pixels(), "{screen:?} {pair:?}");
                }
            });
        }
    }
    #[test]
    fn toolbar_uses_the_same_hit_boxes_on_negative_and_scaled_screens() {
        for scale in [1., 1.25, 1.5, 2.] {
            let b = Bounds { x: -1920, y: -800, width: 1920, height: 1080 };
            let panel = Panel::new(b, scale);
            let at =
                |x, y| Pt { x: panel.rect.left + scaled(x, scale), y: panel.rect.top + scaled(y, scale) };
            assert_eq!(panel.hit(at(0, -1)), None);
            for (l, r, button) in ITEMS {
                assert_eq!(panel.hit(at((l + r) / 2, 20)), Some(button));
            }
            assert_eq!(panel.hit(at(164, 56)), Some(Button::Padding));
            assert_eq!(panel.hit(at(WIDTH, 20)), None);
        }
    }
}
