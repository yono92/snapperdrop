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

pub(super) unsafe fn shade(dc: HDC, client: RECT, origin: RECT, highlight: Option<BoxPx>) {
    // SAFETY: 모든 그림은 현재 모니터의 클라이언트 영역에서 잘린다.
    unsafe {
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, color(0x0c1d1b));
        FillRect(dc, &client, brush);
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
            SetDCBrushColor(dc, CLEAR);
            FillRect(dc, &bounds, brush);
            for c in [0x022920, 0x69ffbc, 0x69ffbc, 0x69ffbc] {
                SetDCBrushColor(dc, color(c));
                FrameRect(dc, &bounds, brush);
                InflateRect(&mut bounds, -1, -1);
                if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_each_mode_on_a_memory_bitmap() {
        use std::ptr::null_mut;
        // SAFETY: 화면과 연결하지 않은 시험용 비트맵에 그려 도구의 선택 색과 위치만 대조한다.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            assert!(!dc.is_null());
            let w = WIDTH * 2;
            let h = HEIGHT * 2;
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
                for (j, pixel) in std::slice::from_raw_parts(bits.cast::<u8>(), (w * h * 4) as usize)
                    .chunks_exact(4)
                    .enumerate()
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
            SelectObject(dc, old);
            DeleteObject(bitmap);
            DeleteDC(dc);
            if std::env::var_os("SNAPPER_TEST_TOOLBAR").is_some() {
                let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("artifacts/008-windows");
                std::fs::create_dir_all(&dir).unwrap();
                preview.save(dir.join("toolbar-ko.png")).unwrap();
            }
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
