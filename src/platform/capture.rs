use crate::domain::{
    region::{Bounds, Pixels},
    Code,
};
use image::RgbaImage;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub id: u32,
    pub bounds: Bounds,
    pub scale: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_rejects_disconnected_moved_rescaled_or_replaced_monitors() {
        let bounds = Bounds { x: -1280, y: 0, width: 1280, height: 720 };
        let screen = Screen { id: 1, bounds, scale: 1.25 };
        assert_eq!(verify_layout(&[screen], &[screen]), Ok(()));
        assert_eq!(verify_layout(&[screen], &[]), Err(Code::DisplayChanged));
        for changed in [
            Screen { id: 2, ..screen },
            Screen { scale: 1.5, ..screen },
            Screen { bounds: Bounds { x: 0, ..bounds }, ..screen },
            Screen { bounds: Bounds { width: 1440, ..bounds }, ..screen },
        ] {
            assert_eq!(verify_layout(&[screen], &[changed]), Err(Code::DisplayChanged));
        }
    }
}

fn metadata(m: &xcap::Monitor) -> Result<(u32, Bounds), Code> {
    let failed = |_| Code::DisplayChanged;
    let id = m.id().map_err(failed)?;
    let bounds = Bounds {
        x: m.x().map_err(failed)?,
        y: m.y().map_err(failed)?,
        width: m.width().map_err(failed)?,
        height: m.height().map_err(failed)?,
    };
    if bounds.width == 0 || bounds.height == 0 {
        return Err(Code::AreaUnavailable);
    }
    Ok((id, bounds))
}

pub fn verify_layout(before: &[Screen], after: &[Screen]) -> Result<(), Code> {
    if !before.is_empty() && before == after {
        Ok(())
    } else {
        Err(Code::DisplayChanged)
    }
}

pub fn screens() -> Result<Vec<Screen>, Code> {
    let mut screens = Vec::new();
    for monitor in xcap::Monitor::all().map_err(|_| Code::AreaUnavailable)? {
        let (id, bounds) = metadata(&monitor)?;
        // 네이티브 선택 창과 xcap이 모두 물리 좌표를 쓴다. 배율은 변경 감지에만 쓴다.
        let scale = f64::from(monitor.scale_factor().map_err(|_| Code::DisplayChanged)?);
        if !scale.is_finite() || scale <= 0.0 {
            return Err(Code::DisplayChanged);
        }
        screens.push(Screen { id, bounds, scale });
    }
    screens.sort_by_key(|s| s.id);
    if screens.is_empty() || screens.windows(2).any(|w| w[0].id == w[1].id) {
        return Err(Code::DisplayChanged);
    }
    Ok(screens)
}

pub fn wait_for_hide() -> Result<(), Code> {
    // SAFETY: DwmFlush는 매개변수나 수명 제약이 없는 합성 대기 함수다.
    unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.map_err(|_| Code::CaptureFailed)?;
    Ok(())
}

impl Screen {
    pub fn read(&self, selected: Pixels) -> Result<RgbaImage, Code> {
        for monitor in xcap::Monitor::all().map_err(|_| Code::DisplayChanged)? {
            let (id, native) = metadata(&monitor)?;
            if id != self.id {
                continue;
            }
            if native != self.bounds {
                return Err(Code::DisplayChanged);
            }
            let region = selected.native_region(self.bounds, native)?;
            let image = monitor
                .capture_region(region.x, region.y, region.width, region.height)
                .map_err(|_| Code::CaptureFailed)?;
            if image.dimensions() != (selected.width, selected.height) {
                return Err(Code::DisplayChanged);
            }
            return Ok(image);
        }
        Err(Code::DisplayChanged)
    }
}
