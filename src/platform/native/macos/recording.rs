//! The picker and ScreenCaptureKit bridge are built by clang on macOS.
use super::*;
use crate::storage::video::{Movie, Session};
use std::{ffi::c_void, path::Path, sync::Arc};

use crate::storage::video::effects::{Focus, Gesture, Overlay, Pointer};

#[repr(C)]
#[derive(Default)]
struct Sample {
    x: i32,
    y: i32,
    buttons: u8,
    pointer: u8,
    key: u16,
    focus: u64,
}

impl Sample {
    fn focus(&self) -> Option<Focus> {
        use Gesture::*;
        let known = [
            Copy, Paste, Undo, Cut, Redo, SelectAll, Save, Find, Enter, Esc, Tab, Left, Right, Up, Down,
            Back, Forward,
        ];
        (self.focus != 0).then(|| Focus {
            id: self.focus,
            gesture: known.into_iter().find(|g| *g as u16 == self.key),
        })
    }
}

extern "C" {
    fn sd_key_access() -> bool;
    fn sd_sample(handle: *mut c_void, pointer: bool, clicks: bool, keys: bool, out: *mut Sample) -> bool;
    fn sd_pick(mode: i32, rate: u32, ko: bool, cursor: bool, w: *mut u32, h: *mut u32) -> *mut c_void;
    fn sd_frame(handle: *mut c_void, rgba: *mut u8, len: usize) -> i32;
    fn sd_enable_audio(handle: *mut c_void) -> bool;
    fn sd_audio(handle: *mut c_void, dest: *mut i16, capacity: usize, age: *mut u64) -> i32;
    fn sd_release(handle: *mut c_void);
}
struct Source(*mut c_void);
impl Drop for Source {
    fn drop(&mut self) {
        // SAFETY: this is the sole owner of one retained selection.
        unsafe { sd_release(self.0) }
    }
}
pub(crate) fn video(
    lang: Language,
    target: CaptureTarget,
    session: &Session,
    dir: &Path,
) -> Result<Arc<Movie>, Code> {
    let access = core_graphics::access::ScreenCaptureAccess;
    if !access.preflight() && !access.request() {
        return Err(Code::PermissionDenied);
    }
    let opt = &session.options;
    // SAFETY: permission query only. A denied check never opens a settings dialog.
    if opt.navigation && !unsafe { sd_key_access() } {
        return Err(Code::PermissionDenied);
    }
    let before = layout()?;
    let mode = match target {
        CaptureTarget::Area => 0,
        CaptureTarget::Window => 1,
        CaptureTarget::Screen => 2,
    };
    let (mut w, mut h) = (0, 0);
    // SAFETY: the bridge returns dimensions and ownership after the picker closes.
    let raw = unsafe {
        sd_pick(
            mode,
            session.options.rate.fps(),
            lang == Language::Korean,
            opt.cursor,
            &mut w,
            &mut h,
        )
    };
    if raw.is_null() {
        return Err(if w == u32::MAX {
            Code::AreaUnavailable
        } else {
            Code::Cancelled
        });
    }
    let source = Source(raw);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 9_000_000 {
        return Err(Code::InvalidSelection);
    }
    let mut overlay = Overlay::default();
    let mut last = None;
    let enabled = opt.clicks || opt.cursor || opt.navigation;
    // SAFETY: configure only the selected, retained stream before its first start.
    if opt.system && !unsafe { sd_enable_audio(source.0) } {
        return Err(Code::VideoAudio);
    }
    let mut pcm = vec![0i16; if opt.system { 48000 } else { 0 }];
    session.capture_with_audio(
        dir,
        |live| {
            if layout()? != before {
                return Err(Code::DisplayChanged);
            }
            let mut output = if live {
                vec![0; w as usize * h as usize * 4]
            } else {
                Vec::new()
            };
            // SAFETY: the bridge writes synchronously and checks capacity before copying.
            let result = unsafe { sd_frame(source.0, output.as_mut_ptr(), output.len()) };
            if result < 0 {
                return Err(Code::CaptureFailed);
            }
            if !live {
                overlay = Overlay::default();
                last = None;
                return Ok(None);
            }
            let next = if result == 1 {
                image::RgbaImage::from_raw(w, h, output)
            } else {
                None
            };
            if !enabled {
                return Ok(next);
            }
            if next.is_some() {
                last = next;
            }
            let Some(mut frame) = last.clone() else {
                return Ok(None);
            };
            let mut sample = Sample::default();
            // SAFETY: the source stays alive for this synchronous call. Sample has C layout.
            if !unsafe {
                sd_sample(
                    source.0,
                    opt.cursor || opt.clicks,
                    opt.clicks,
                    opt.navigation,
                    &mut sample,
                )
            } {
                return Err(Code::PermissionDenied);
            }
            let pointer = (sample.pointer != 0).then_some(Pointer {
                x: sample.x,
                y: sample.y,
                left: sample.buttons & 1 != 0,
                right: sample.buttons & 2 != 0,
            });
            overlay.draw(&mut frame, opt, session.elapsed(), pointer, sample.focus());
            Ok(Some(frame))
        },
        |audio, elapsed| {
            if !opt.system {
                return Ok(());
            }
            let mut age = 0;
            // SAFETY: source lives through capture. The bridge writes at most pcm.len() samples.
            let n = unsafe { sd_audio(source.0, pcm.as_mut_ptr(), pcm.len(), &mut age) };
            if n < 0 || n as usize > pcm.len() {
                return Err(Code::VideoAudio);
            }
            audio.system_pcm(
                &pcm[..n as usize],
                elapsed.saturating_sub(std::time::Duration::from_micros(age)),
            )
        },
    )
}
