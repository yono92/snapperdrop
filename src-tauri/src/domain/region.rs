use super::Code;
use serde::Deserialize;

#[derive(Debug, Copy, Clone, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pixels {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Pixels {
    /// xcap이 받는 좌표로 변환한 뒤 양 끝이 같은 물리 픽셀에 대응할 때만 허용한다.
    pub fn native_region(self, screen: Bounds, native: Bounds) -> Result<Self, Code> {
        let axis = |start: u32, len: u32, pixels: u32, steps: u32| {
            let end = start.checked_add(len).filter(|&n| n <= pixels)
                .ok_or(Code::InvalidSelection)?;
            if len == 0 || steps == 0 { return Err(Code::InvalidSelection); }
            if pixels == steps { return Ok((start, len)); }
            let (p, n) = (u64::from(pixels), u64::from(steps));
            let (a, b) = (u64::from(start), u64::from(end));
            let (left, right, first, last) = if steps < pixels {
                let convert = |v| (v * n + p / 2) / p;
                let restore = |v| (v * p + n / 2) / n;
                let (lo, hi) = (convert(a), convert(b));
                (lo, hi, restore(lo), restore(hi))
            } else {
                let (lo, hi) = ((a * n).div_ceil(p), b * n / p);
                (lo, hi, lo * p / n, (hi * p).div_ceil(n))
            };
            if right <= left || (first, last) != (a, b) { return Err(Code::PixelAlignment); }
            Ok((left as u32, (right - left) as u32))
        };
        let (x, width) = axis(self.x, self.width, screen.width, native.width)?;
        let (y, height) = axis(self.y, self.height, screen.height, native.height)?;
        Ok(Self { x, y, width, height })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reversed_mixed_dpi_and_negative_monitor_origin() {
        let view = Bounds { x: -1920, y: -360, width: 1920, height: 1080 };
        let rect = Rect { x1: 220., y1: 140., x2: 20., y2: 40. };
        assert_eq!(view.region(rect, 1.5), Ok(Pixels { x: 30, y: 60, width: 300, height: 150 }));
        assert_eq!(view.region(rect, 1.25), Ok(Pixels { x: 25, y: 50, width: 250, height: 125 }));
        assert_eq!(view.region(rect, 1.), Ok(Pixels { x: 20, y: 40, width: 200, height: 100 }));
    }

    #[test]
    fn clamp_fractional_edges_and_reject_empty_or_untrusted_values() {
        let view = Bounds { x: 0, y: 0, width: 150, height: 90 };
        let rect = Rect { x1: -4., y1: 3.5, x2: 100.5, y2: 20.25 };
        assert_eq!(view.region(rect, 1.5), Ok(Pixels { x: 0, y: 5, width: 150, height: 26 }));
        for invalid in [
            Rect { x2: -1., ..rect }, Rect { x1: 100.5, ..rect },
            Rect { y2: f64::NAN, ..rect }, Rect { x2: f64::INFINITY, ..rect },
        ] {
            assert!(view.region(invalid, 1.5).is_err());
        }
        assert!(view.region(rect, 0.).is_err());
    }

    #[test]
    fn card_flips_left_and_up_on_negative_monitor() {
        let screen = Bounds { x: -1920, y: 0, width: 1920, height: 1040 };
        assert_eq!(screen.near((-12, 1032), (420, 510), 12), (-444, 510));
        assert_eq!(screen.near((-1920, 0), (420, 510), 12), (-1908, 12));
    }

    #[test]
    fn card_stays_outside_the_photo_when_clicked_near_an_edge() {
        let area = Bounds { x: -1600, y: -120, width: 1600, height: 960 };
        let selected = area.absolute(Pixels { x: 800, y: 200, width: 770, height: 600 });
        assert_eq!((selected.x, selected.y), (-800, 80));
        let (x, y) = area.beside((-30, 680), (400, 450), 12, selected);
        assert!(x >= -1600 && x + 400 <= selected.x - 12);
        assert!(y >= -120 && y + 450 <= 840);
        let (x, y) = area.beside((-810, 220), (400, 450), 12, area);
        assert!(x >= -1600 && x + 400 <= 0);
        assert!(y >= -120 && y + 450 <= 840);
    }

    #[test]
    fn avoid_the_area_for_both_selection_directions() {
        let screen = Bounds { x: 0, y: 0, width: 1440, height: 900 };
        let area = Bounds { x: 100, y: 120, width: 700, height: 500 };
        for pointer in [(100, 120), (800, 620), (100, 620), (800, 120)] {
            let (x, y) = screen.beside(pointer, (416, 520), 12, area);
            assert!(x >= 812 && x + 416 <= 1440 && y >= 0 && y + 520 <= 900);
        }
    }

    #[test]
    fn refuse_unrepresentable_edges_before_capture_without_enlarging_the_requested_area() {
        let monitor = Bounds { x: -3840, y: 0, width: 3840, height: 2160 };
        let retina = Bounds { x: -1920, y: 0, width: 1920, height: 1080 };
        let selected = Pixels { x: 20, y: 24, width: 220, height: 180 };
        assert_eq!(selected.native_region(monitor, monitor), Ok(selected));
        assert_eq!(selected.native_region(monitor, retina),
            Ok(Pixels { x: 10, y: 12, width: 110, height: 90 }));
        let odd = Pixels { x: 21, ..selected };
        assert_eq!(odd.native_region(monitor, retina), Err(Code::PixelAlignment));
        let over = Pixels { width: u32::MAX, ..selected };
        assert_eq!(over.native_region(monitor, retina), Err(Code::InvalidSelection));
        let bottom = Pixels { x: 0, y: 2158, width: 3840, height: 2 };
        assert_eq!(bottom.native_region(monitor, retina),
            Ok(Pixels { x: 0, y: 1079, width: 1920, height: 1 }));
    }

    #[test]
    fn fractional_monitor_grid_uses_real_extent_for_shared_edges() {
        let physical = Bounds { x: 0, y: 0, width: 1366, height: 768 };
        let logical = Bounds { x: 0, y: 0, width: 911, height: 512 };
        for i in 0..logical.width {
            let edge = |x: u32| (x * physical.width + logical.width / 2) / logical.width;
            let selected = Pixels { x: edge(i), y: 0, width: edge(i + 1) - edge(i), height: 768 };
            let native = selected.native_region(physical, logical).unwrap();
            assert_eq!((native.x, native.width, native.height), (i, 1, 512));
        }
    }
}

impl Bounds {
    pub fn absolute(self, region: Pixels) -> Self {
        Self {
            x: self.x.saturating_add_unsigned(region.x),
            y: self.y.saturating_add_unsigned(region.y),
            width: region.width,
            height: region.height,
        }
    }

    /// 포인터 옆을 우선하고, 선택 영역과 겹치면 네 방향의 남은 공간도 확인한다.
    pub fn beside(&self, point: (i32, i32), size: (u32, u32), gap: i32, photo: Self) -> (i32,i32) {
        let preferred = self.near(point, size, gap);
        let candidates = |start: i32, extent: u32, window: u32, p: i32, anchor: i32, len: u32| {
            let last = start.saturating_add_unsigned(extent.saturating_sub(window));
            [
                p,
                anchor.saturating_sub_unsigned(window).saturating_sub(gap).clamp(start, last),
                anchor.saturating_add_unsigned(len).saturating_add(gap).clamp(start, last),
            ]
        };
        let xs = candidates(self.x, self.width, size.0, preferred.0, photo.x, photo.width);
        let ys = candidates(self.y, self.height, size.1, preferred.1, photo.y, photo.height);
        let overlap = |a: i32, w: u32, b: i32, h: u32| {
            let end = (i64::from(a) + i64::from(w)).min(i64::from(b) + i64::from(h));
            (end - i64::from(a.max(b))).max(0) as u64
        };
        xs.into_iter().flat_map(|x| ys.into_iter().map(move |y| (x,y)))
            .min_by_key(|&(x,y)| {
                let shared = overlap(x,size.0,photo.x,photo.width) * overlap(y,size.1,photo.y,photo.height);
                let distance = u64::from(x.abs_diff(preferred.0)) + u64::from(y.abs_diff(preferred.1));
                (shared, distance)
            })
            .unwrap_or(preferred)
    }

    pub fn region(&self, rect: Rect, scale: f64) -> Result<Pixels, Code> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err(Code::DisplayChanged);
        }
        let axis = |a: f64, b: f64, limit: u32| -> Result<(u32, u32), Code> {
            if !a.is_finite() || !b.is_finite() || a == b {
                return Err(Code::InvalidSelection);
            }
            let edge = |v: f64| {
                let px = (v * scale).clamp(0., f64::from(limit));
                if (px - px.round()).abs() < 1e-8 { px.round() } else { px }
            };
            let start = edge(a.min(b)).floor() as u32;
            let end = edge(a.max(b)).ceil() as u32;
            if start >= end { return Err(Code::InvalidSelection); }
            Ok((start, end - start))
        };
        let (x, width) = axis(rect.x1, rect.x2, self.width)?;
        let (y, height) = axis(rect.y1, rect.y2, self.height)?;
        Ok(Pixels { x, y, width, height })
    }

    pub fn near(&self, point: (i32, i32), size: (u32, u32), gap: i32) -> (i32, i32) {
        let axis = |p: i32, start: i32, length: u32, window: u32| {
            let end = start.saturating_add_unsigned(length.saturating_sub(window));
            let preferred = p.saturating_add(gap);
            let alternate = p.saturating_sub(gap).saturating_sub_unsigned(window);
            (if preferred <= end { preferred } else { alternate }).clamp(start, end)
        };
        (axis(point.0, self.x, self.width, size.0), axis(point.1, self.y, self.height, size.1))
    }
}
