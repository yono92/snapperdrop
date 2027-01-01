//! Timed, explicitly selected desktop region. Keep at most two viewports in memory.
use super::{exports, scroll};
use crate::domain::Code;
use image::RgbaImage;
use std::{
    borrow::Cow,
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};
use tempfile::NamedTempFile;

pub(crate) enum Output {
    Gif(PathBuf),
    Scroll,
}

pub(crate) fn capture(
    output: Output,
    mut check: impl FnMut() -> Result<(), Code>,
    mut read: impl FnMut() -> Result<RgbaImage, Code>,
) -> Result<Option<RgbaImage>, Code> {
    check()?;
    let start = Instant::now();
    let first = read()?;
    let frame_size = first.dimensions();
    match output {
        Output::Scroll => {
            let mut stitched = first;
            let mut changed = false;
            while start.elapsed() < Duration::from_secs(6) {
                std::thread::sleep(Duration::from_millis(180));
                check()?;
                if start.elapsed() >= Duration::from_secs(6) {
                    break;
                }
                let next = read()?;
                if next.dimensions() != frame_size {
                    return Err(Code::DisplayChanged);
                }
                let tail = stitched.as_raw().len() - next.as_raw().len();
                if &stitched.as_raw()[tail..] == next.as_raw() {
                    continue;
                }
                stitched = scroll::join(stitched, next)?;
                changed = true;
            }
            check()?;
            changed.then_some(Some(stitched)).ok_or(Code::InvalidSelection)
        }
        Output::Gif(dir) => {
            let mut staged = NamedTempFile::new_in(&dir).map_err(|_| Code::StorageFailed)?;
            let mut encoded = 0;
            let mut gif = Writer::new(&mut staged, frame_size)?;
            let limit = Duration::from_secs(5);
            let mut last = Duration::ZERO;
            let mut frame = first;
            loop {
                let due = last + Duration::from_millis(125);
                std::thread::sleep(due.saturating_sub(start.elapsed()));
                check()?;
                let elapsed = start.elapsed().min(limit);
                // Round the cumulative timeline, so 125 ms frames alternate 12 and 13 ticks.
                let ticks = |t: Duration| (t.as_millis() + 5) / 10;
                gif.push(
                    &frame,
                    Duration::from_millis(((ticks(elapsed) - ticks(last)) * 10) as u64),
                )?;
                encoded += 1;
                if start.elapsed() >= limit {
                    break;
                }
                last = elapsed;
                frame = read()?;
            }
            gif.finish()?;
            check()?;
            if encoded < 2 {
                return Err(Code::CaptureFailed);
            }
            exports::publish(staged, "gif")?;
            Ok(None)
        }
    }
}

struct Writer<W: Write> {
    encoder: gif::Encoder<W>,
    input: (u32, u32),
    width: u16,
    height: u16,
}

impl<W: Write> Writer<W> {
    fn new(out: W, input: (u32, u32)) -> Result<Self, Code> {
        if input.0 == 0 || input.1 == 0 {
            return Err(Code::InvalidSelection);
        }
        let scale = (1280.0 / input.0 as f64).min(720.0 / input.1 as f64).min(1.0);
        let width = ((input.0 as f64 * scale).round() as u16).max(1);
        let height = ((input.1 as f64 * scale).round() as u16).max(1);
        // One fixed RGB332 palette avoids a per-frame colour search and palette flicker.
        let mut palette = Vec::with_capacity(768);
        for n in 0..256u16 {
            palette
                .extend([(n >> 5) * 255 / 7, ((n >> 2) & 7) * 255 / 7, (n & 3) * 255 / 3].map(|v| v as u8));
        }
        let mut encoder = gif::Encoder::new(out, width, height, &palette).map_err(|_| Code::StorageFailed)?;
        encoder
            .set_repeat(gif::Repeat::Infinite)
            .map_err(|_| Code::StorageFailed)?;
        Ok(Self {
            encoder,
            input,
            width,
            height,
        })
    }

    fn push(&mut self, image: &RgbaImage, duration: Duration) -> Result<(), Code> {
        if self.input != image.dimensions() {
            return Err(Code::DisplayChanged);
        }
        let (width, height) = (self.width, self.height);
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        for row in 0..u32::from(height) {
            let y = row * self.input.1 / u32::from(height);
            for col in 0..u32::from(width) {
                let x = col * self.input.0 / u32::from(width);
                let [r, g, b, _] = image.get_pixel(x, y).0;
                pixels.push((r & 224) | ((g >> 3) & 28) | (b >> 6));
            }
        }
        let frame = gif::Frame {
            width,
            height,
            delay: ((duration.as_millis() + 5) / 10).clamp(1, 65535) as u16,
            buffer: Cow::Owned(pixels),
            ..Default::default()
        };
        self.encoder.write_frame(&frame).map_err(|_| Code::StorageFailed)
    }

    fn finish(self) -> Result<(), Code> {
        self.encoder
            .into_inner()
            .map(|_| ())
            .map_err(|_| Code::StorageFailed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_leaves_no_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut cancel = false;
        let result = capture(
            Output::Gif(dir.path().to_owned()),
            || {
                if cancel {
                    return Err(Code::Cancelled);
                }
                cancel = true;
                Ok(())
            },
            || Ok(RgbaImage::new(28, 22)),
        );
        assert_eq!(result, Err(Code::Cancelled));
        assert_eq!(dir.path().read_dir().unwrap().count(), 0);
    }

    #[test]
    fn decodes_two_distinct_timed_frames_and_rejects_layout_changes() {
        let mut output = vec![];
        let mut writer = Writer::new(&mut output, (49, 31)).unwrap();
        for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
            let frame = RgbaImage::from_pixel(49, 31, image::Rgba(color));
            writer.push(&frame, Duration::from_millis(120)).unwrap();
        }
        assert!(matches!(
            writer.push(&RgbaImage::new(5, 5), Duration::ZERO),
            Err(Code::DisplayChanged)
        ));
        writer.finish().unwrap();
        let mut decoder = gif::DecodeOptions::new().read_info(&output[..]).unwrap();
        for color in [224, 28] {
            let frame = decoder.read_next_frame().unwrap().unwrap();
            assert_eq!((frame.width, frame.height, frame.delay), (49, 31, 12));
            assert!(frame.buffer.iter().all(|p| *p == color));
        }
        assert!(decoder.read_next_frame().unwrap().is_none());
    }
}
