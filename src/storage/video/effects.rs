//! Render only the current recording's approved gestures. No text input or event log.
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Style {
    pub size: super::Rate,
    pub opacity: super::Rate,
    pub duration: super::Rate,
    pub anchor: super::Rate,
    pub tint: super::Rate,
}

impl Style {
    fn scale(self) -> i32 {
        self.size.choose(2, 3, 4)
    }
    fn alpha(self) -> u8 {
        self.opacity.choose(128, 204, 255)
    }
    fn accent(self) -> [u8; 3] {
        self.tint.choose([255, 195, 41], [13, 230, 167], [244, 112, 207])
    }
    fn lifetime(self) -> u64 {
        self.duration.choose(500, 1000, 1800)
    }
}

impl super::Rate {
    pub(crate) fn choose<T>(self, low: T, mid: T, high: T) -> T {
        match self {
            Self::Low => low,
            Self::Standard => mid,
            Self::High => high,
        }
    }
}

#[derive(Default, Clone, Copy)]
pub(crate) struct Pointer {
    pub x: i32,
    pub y: i32,
    pub left: bool,
    pub right: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(target_os = "linux", allow(dead_code))] // Native shortcut sources are platform-specific.
pub(crate) enum Gesture {
    Copy = 1,
    Paste,
    Undo,
    Cut,
    Redo,
    SelectAll,
    Save,
    Find,
    Enter,
    Esc,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Back,
    Forward,
}
impl Gesture {
    pub(crate) fn label(self) -> &'static str {
        use Gesture::*;
        let primary = cfg!(target_os = "macos");
        match self {
            Copy if primary => "CMD+C",
            Paste if primary => "CMD+V",
            Undo if primary => "CMD+Z",
            Cut if primary => "CMD+X",
            Redo if primary => "CMD+SHIFT+Z",
            SelectAll if primary => "CMD+A",
            Save if primary => "CMD+S",
            Find if primary => "CMD+F",
            Copy => "CTRL+C",
            Paste => "CTRL+V",
            Undo => "CTRL+Z",
            Cut => "CTRL+X",
            Redo => "CTRL+Y",
            SelectAll => "CTRL+A",
            Save => "CTRL+S",
            Find => "CTRL+F",
            Enter => "ENTER",
            Esc => "ESC",
            Tab => "TAB",
            Left => "LEFT",
            Right => "RIGHT",
            Up => "UP",
            Down => "DOWN",
            Back if primary => "CMD+LEFT",
            Forward if primary => "CMD+RIGHT",
            Back => "ALT+LEFT",
            Forward => "ALT+RIGHT",
        }
    }
}
/// A verified non-editing focus. Losing this value immediately clears the badge.
#[derive(Clone, Copy)]
pub(crate) struct Focus {
    pub id: u64,
    pub gesture: Option<Gesture>,
}

#[derive(Clone, Copy)]
struct Pulse {
    x: i32,
    y: i32,
    at: u64,
    right: bool,
    double: bool,
}

#[derive(Default)]
pub(crate) struct Overlay {
    pulse: Option<Pulse>,
    buttons: Option<(bool, bool)>,
    badge: Option<(u64, Gesture, u64)>,
}
impl Overlay {
    // The caller checks the recording boundaries before passing a pointer.
    pub(crate) fn sample_buttons(&mut self, pointer: Option<Pointer>, time: Duration) {
        let now = time.as_millis() as u64;
        if let Some(p) = pointer {
            if let Some((l, r)) = self.buttons {
                let left = p.left && !l;
                let right = p.right && !r;
                if left || right {
                    let double = self.pulse.is_some_and(|old| {
                        !old.double
                            && old.right == right
                            && now.saturating_sub(old.at) <= 450
                            && old.x.abs_diff(p.x) <= 6
                            && old.y.abs_diff(p.y) <= 6
                    });
                    self.pulse = Some(Pulse {
                        x: p.x,
                        y: p.y,
                        at: now,
                        right,
                        double,
                    });
                }
            }
            self.buttons = Some((p.left, p.right));
        } else {
            // A drag into the area must never manufacture a click.
            self.buttons = None;
        }
    }

    pub(crate) fn draw(
        &mut self,
        frame: &mut RgbaImage,
        options: &super::Options,
        time: Duration,
        pointer: Option<Pointer>,
        focus: Option<Focus>,
    ) {
        let style = options.style;
        let now = time.as_millis() as u64;
        let s = style.scale();
        let pointer = pointer
            .filter(|p| p.x >= 0 && p.y >= 0 && p.x < frame.width() as i32 && p.y < frame.height() as i32);
        if options.clicks {
            self.sample_buttons(pointer, time);
            if let Some(p) = self.pulse {
                let age = now.saturating_sub(p.at);
                let life = style.lifetime() * 2 / 3;
                if age < life {
                    let t = age as f32 / life as f32;
                    let color = if p.right { [255, 98, 54] } else { style.accent() };
                    let a = (style.alpha() as f32 * (1.0 - t * t)) as u8;
                    let radius = (s as f32 * (5.0 + 10.0 * t)) as i32;
                    for radius in [Some(radius), p.double.then_some(radius - s * 3)]
                        .into_iter()
                        .flatten()
                    {
                        disk(frame, p.x, p.y, radius + 1, radius - s - 1, [22, 29, 40], a / 2);
                        disk(frame, p.x, p.y, radius, radius - s, color, a);
                    }
                }
            }
        }
        if options.cursor {
            if let Some(p) = pointer {
                disk(frame, p.x, p.y, 7 * s, 0, style.accent(), style.alpha() / 4);
                disk(frame, p.x, p.y, 7 * s, 7 * s - 2, style.accent(), style.alpha());
                let edge = (s / 2).max(1);
                for y in 0..8 * s {
                    let end = (y * 3 / 4).min(4 * s);
                    for x in 0..=end {
                        if y > 5 * s && (x < y / 2 - s || x > y / 2 + s / 2) {
                            continue;
                        }
                        let border = x < edge || x > end - edge || y == 5 * s || y >= 8 * s - edge;
                        blend(
                            frame,
                            p.x + x,
                            p.y + y,
                            if border { [14, 24, 37] } else { style.accent() },
                            style.alpha(),
                        );
                    }
                }
            }
        }
        if options.navigation {
            if let Some(f) = focus {
                if self.badge.is_some_and(|(id, _, _)| id != f.id) {
                    self.badge = None;
                }
                if let Some(key) = f.gesture {
                    self.badge = Some((f.id, key, now));
                }
            } else {
                self.badge = None;
            }
            if let Some((_, key, last)) = self.badge {
                if now.saturating_sub(last) < style.lifetime() {
                    badge(frame, key.label(), style);
                } else {
                    self.badge = None;
                }
            }
        }
    }
}

fn blend(frame: &mut RgbaImage, x: i32, y: i32, color: [u8; 3], alpha: u8) {
    if let Some(p) = frame.get_pixel_mut_checked(x as u32, y as u32) {
        let a = u32::from(alpha);
        for (dest, src) in p.0[..3].iter_mut().zip(color) {
            *dest = ((u32::from(*dest) * (255 - a) + u32::from(src) * a + 127) / 255) as u8;
        }
    }
}
fn disk(frame: &mut RgbaImage, x: i32, y: i32, r: i32, inner: i32, color: [u8; 3], a: u8) {
    for dy in -r..=r {
        for dx in -r..=r {
            let d = dx * dx + dy * dy;
            if d <= r * r && d >= inner * inner {
                blend(frame, x + dx, y + dy, color, a);
            }
        }
    }
}

// Small independent bitmap alphabet for fixed shortcut labels. No keyboard text reaches this renderer.
fn glyph(ch: u8) -> [u8; 7] {
    match ch {
        b'A' => [14, 17, 17, 31, 17, 17, 17],
        b'B' => [30, 17, 17, 30, 17, 17, 30],
        b'C' => [14, 17, 16, 16, 16, 17, 14],
        b'D' => [30, 17, 17, 17, 17, 17, 30],
        b'E' => [31, 16, 16, 30, 16, 16, 31],
        b'F' => [31, 16, 16, 30, 16, 16, 16],
        b'G' => [14, 17, 16, 23, 17, 17, 14],
        b'H' => [17, 17, 17, 31, 17, 17, 17],
        b'I' => [14, 4, 4, 4, 4, 4, 14],
        b'L' => [16, 16, 16, 16, 16, 16, 31],
        b'M' => [17, 27, 21, 21, 17, 17, 17],
        b'N' => [17, 25, 25, 21, 19, 19, 17],
        b'O' => [14, 17, 17, 17, 17, 17, 14],
        b'P' => [30, 17, 17, 30, 16, 16, 16],
        b'R' => [30, 17, 17, 30, 20, 18, 17],
        b'S' => [15, 16, 16, 14, 1, 1, 30],
        b'T' => [31, 4, 4, 4, 4, 4, 4],
        b'U' => [17, 17, 17, 17, 17, 17, 14],
        b'V' => [17, 17, 17, 17, 17, 10, 4],
        b'W' => [17, 17, 17, 21, 21, 27, 17],
        b'X' => [17, 17, 10, 4, 10, 17, 17],
        b'Y' => [17, 17, 10, 4, 4, 4, 4],
        b'Z' => [31, 1, 2, 4, 8, 16, 31],
        b'+' => [0, 4, 4, 31, 4, 4, 0],
        _ => [0; 7],
    }
}
fn badge(frame: &mut RgbaImage, label: &str, style: Style) {
    let cols = label.len() as i32 * 6 + 7;
    let fw = frame.width() as i32;
    let fh = frame.height() as i32;
    let s = style.scale().min(fw / (cols + 8)).min(fh / 20);
    if s < 1 {
        return;
    }
    let (w, h) = (s * cols, s * 13);
    let x = style.anchor.choose(4 * s, (fw - w) / 2, fw - w - 4 * s);
    let y = fh - h - 4 * s;
    for j in 0..h {
        for i in 0..w {
            let r = s * 2;
            let dx = (r - i.min(w - 1 - i)).max(0);
            let dy = (r - j.min(h - 1 - j)).max(0);
            if dx * dx + dy * dy <= r * r {
                blend(frame, x + i, y + j, [13, 21, 37], style.alpha());
            }
        }
    }
    for (i, ch) in label.bytes().enumerate() {
        let color = if ch == b'+' {
            style.accent()
        } else {
            [250, 252, 255]
        };
        for (row, bits) in glyph(ch).into_iter().enumerate() {
            for col in 0..5 {
                if bits & (16 >> col) == 0 {
                    continue;
                }
                for v in 0..s {
                    for u in 0..s {
                        blend(
                            frame,
                            x + (4 + i as i32 * 6 + col) * s + u,
                            y + (3 + row as i32) * s + v,
                            color,
                            style.alpha(),
                        );
                    }
                }
            }
        }
    }
}
