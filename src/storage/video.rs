//! One user-selected stream. Never collect video frames in the UI or photo library.
pub(crate) mod effects;
mod media;
use crate::domain::Code;
use image::RgbaImage;
#[cfg(windows)]
pub(crate) use media::audio::devices;
pub(crate) use media::codec::{Format, Mode};
pub(crate) use media::{available, edit, free_bytes, play, preview, share, Movie, Review};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) enum Rate {
    Low,
    #[default]
    Standard,
    High,
}
impl Rate {
    pub fn fps(self) -> u32 {
        match self {
            Self::Low => 15,
            Self::Standard => 30,
            Self::High => 60,
        }
    }
    fn crf(self) -> &'static str {
        match self {
            Self::Low => "30",
            Self::Standard => "23",
            Self::High => "17",
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct Options {
    pub format: Format,
    pub mode: Mode,
    pub encoder: std::sync::OnceLock<&'static str>,
    pub rate: Rate,
    pub quality: Rate,
    pub clicks: bool,
    pub cursor: bool,
    pub navigation: bool,
    #[cfg(target_os = "linux")]
    pub crop: Option<[u8; 4]>,
    pub style: effects::Style,
    #[cfg(windows)]
    pub endpoints: [Option<String>; 2],
    pub microphone: bool,
    pub system: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    Selecting,
    Ready,
    Live,
    Paused,
    Saving,
    Cancelled,
}
#[derive(Clone, Copy)]
struct Clock {
    stage: Stage,
    elapsed: Duration,
    since: Instant,
    epoch: u64,
}
impl Clock {
    fn elapsed(&self, now: Instant) -> Duration {
        self.elapsed
            + if self.stage == Stage::Live {
                now.saturating_duration_since(self.since)
            } else {
                Duration::ZERO
            }
    }
    fn change(&mut self, next: Stage, now: Instant) -> bool {
        use Stage::*;
        if !matches!(
            (self.stage, next),
            (Selecting, Ready | Cancelled)
                | (Ready, Live | Cancelled)
                | (Live, Paused | Saving)
                | (Paused, Live | Saving)
        ) {
            return false;
        }
        self.elapsed = self.elapsed(now);
        self.since = now;
        self.stage = next;
        self.epoch += 1;
        true
    }
}
pub(crate) struct Session {
    pub id: u64,
    pub options: Options,
    clock: Mutex<Clock>,
    changed: Condvar,
}
impl Session {
    pub fn new(id: u64, options: Options) -> Arc<Self> {
        Arc::new(Self {
            id,
            options,
            changed: Condvar::new(),
            clock: Mutex::new(Clock {
                stage: Stage::Selecting,
                elapsed: Duration::ZERO,
                since: Instant::now(),
                epoch: 0,
            }),
        })
    }
    pub(crate) fn prepare(&self, dir: &Path) -> Result<(), Code> {
        let name = media::codec::probe(dir, &self.options)?;
        self.options.encoder.set(name).map_err(|_| Code::VideoEncoder)
    }
    fn snapshot(&self) -> Clock {
        *self.clock.lock().unwrap()
    }
    #[cfg(target_os = "linux")]
    pub(crate) fn live_epoch(&self) -> Option<u64> {
        let state = self.snapshot();
        (state.stage == Stage::Live).then_some(state.epoch)
    }
    pub fn stage(&self) -> Stage {
        self.snapshot().stage
    }
    pub fn elapsed(&self) -> Duration {
        self.snapshot().elapsed(Instant::now())
    }
    pub fn change(&self, next: Stage) -> bool {
        let changed = self.clock.lock().unwrap().change(next, Instant::now());
        if changed {
            self.changed.notify_all();
        }
        changed
    }
    // Keep the idle polling interval for validation, but don't sleep through
    // the first frame after start/resume. Recheck under the same lock so a
    // transition during source(false) cannot be lost, including pause/resume.
    fn wait_idle(&self, state: Clock, timeout: Duration) {
        let clock = self.clock.lock().unwrap();
        drop(
            self.changed
                .wait_timeout_while(clock, timeout, |current| current.epoch == state.epoch)
                .unwrap(),
        );
    }
    pub fn stop(&self) {
        if !self.change(Stage::Saving) {
            self.change(Stage::Cancelled);
        }
    }
    // Called on the source's thread after the picker has released all overlays.
    // false means release live inputs and only revalidate the target.
    pub fn capture(
        &self,
        dir: &Path,
        source: impl FnMut(bool) -> Result<Option<RgbaImage>, Code>,
    ) -> Result<Arc<Movie>, Code> {
        self.capture_with_audio(dir, source, |_, _| Ok(()))
    }
    pub(crate) fn capture_with_audio(
        &self,
        dir: &Path,
        mut source: impl FnMut(bool) -> Result<Option<RgbaImage>, Code>,
        mut drain: impl FnMut(&mut media::Audio, Duration) -> Result<(), Code>,
    ) -> Result<Arc<Movie>, Code> {
        let fps = self.options.rate.fps();
        if !self.change(Stage::Ready) {
            return Err(Code::Cancelled);
        }
        let mut encoder: Option<media::Encoder> = None;
        let mut last_frame = None;
        let mut interrupted = false;
        let mut dropped = false;
        let mut last_epoch = 0;
        let mut checked = Instant::now();
        let mut audio = media::Audio::default();
        loop {
            let state = self.snapshot();
            let now = Instant::now();
            match state.stage {
                Stage::Saving => break,
                Stage::Cancelled => return Err(Code::Cancelled),
                Stage::Ready | Stage::Selecting => {
                    if now.duration_since(state.since) > Duration::from_secs(180) {
                        return Err(Code::Cancelled);
                    }
                    self.wait_idle(state, Duration::from_millis(30));
                    continue;
                }
                Stage::Paused => {
                    audio.pause()?;
                    if let Err(err) = source(false) {
                        if encoder.is_none() {
                            return Err(err);
                        }
                        interrupted = true;
                        break;
                    }
                    self.wait_idle(state, Duration::from_millis(50));
                    continue;
                }
                Stage::Live => {}
            }
            if last_epoch != state.epoch {
                if last_epoch != 0 {
                    audio.pause()?;
                    if let Err(err) = source(false) {
                        if encoder.is_none() {
                            return Err(err);
                        }
                        interrupted = true;
                        break;
                    }
                }
                if let Err(err) = audio.resume(
                    dir,
                    &self.options,
                    state.elapsed,
                    #[cfg(target_os = "linux")]
                    state.since,
                ) {
                    if encoder.is_none() {
                        return Err(err);
                    }
                    interrupted = true;
                    break;
                }
                last_epoch = state.epoch;
            }
            if let Err(err) = audio
                .poll(state.elapsed(now))
                .and_then(|_| drain(&mut audio, state.elapsed(now)))
            {
                if encoder.is_none() {
                    return Err(err);
                }
                interrupted = true;
                break;
            }
            if self.snapshot().epoch != state.epoch {
                continue;
            }
            if now.duration_since(checked) >= Duration::from_secs(1) {
                if !media::space(dir) {
                    interrupted = true;
                    break;
                }
                checked = now;
            }
            let slot = frame_at(state.elapsed(now), fps);
            if last_frame.is_some_and(|n| n >= slot) {
                thread::sleep(Duration::from_millis(2));
                continue;
            }
            let frame = match source(true) {
                Ok(Some(frame)) => frame,
                Ok(None) => {
                    if self.snapshot().epoch != state.epoch {
                        continue;
                    }
                    // Static windows may produce no new pixels. Maintain real presentation time.
                    if let Some(enc) = &mut encoder {
                        if last_frame.is_some_and(|n| slot > n + u64::from(fps) * 3) {
                            interrupted = true;
                            break;
                        }
                        enc.fill(slot + 1)?;
                        last_frame = Some(slot);
                    } else if now.saturating_duration_since(state.since) > Duration::from_secs(5) {
                        return Err(Code::CaptureFailed);
                    }
                    thread::sleep(Duration::from_millis(3));
                    continue;
                }
                Err(err) if encoder.is_none() => return Err(err),
                Err(_) => {
                    interrupted = true;
                    break;
                }
            };
            // An in-flight frame may have crossed a pause and even a resume.
            if self.snapshot().epoch != state.epoch {
                continue;
            }
            if let Some(prev) = last_frame {
                dropped |= slot > prev + 1;
                if slot > prev + u64::from(fps) * 3 {
                    interrupted = true;
                    break;
                }
            }
            if encoder.is_none() {
                encoder = Some(media::Encoder::start(dir, frame.dimensions(), &self.options)?);
            }
            let enc = encoder.as_mut().unwrap();
            if frame.dimensions() != enc.size {
                interrupted = true;
                break;
            }
            enc.push(slot, frame)?;
            last_frame = Some(slot);
        }
        self.stop();
        let duration = self.elapsed();
        let _ = source(false);
        drop(source);
        audio.pause()?;
        let count = frame_at(duration, fps).max(1);
        let Some(enc) = encoder else {
            return Err(Code::Cancelled);
        };
        enc.finish(count, interrupted, dropped, audio)
    }
}
fn frame_at(time: Duration, fps: u32) -> u64 {
    (time.as_nanos() * u128::from(fps) / 1_000_000_000) as u64
}

#[cfg(all(test, feature = "card-preview"))]
pub(crate) fn example(dir: &Path) -> Arc<Movie> {
    let mut encoder = media::Encoder::start(dir, (320, 180), &Options::default()).unwrap();
    let frame = RgbaImage::from_fn(320, 180, |x, y| image::Rgba([x as u8, (y + 50) as u8, 167, 255]));
    encoder.push(0, frame).unwrap();
    encoder.finish(90, false, false, media::Audio::default()).unwrap()
}

#[cfg(test)]
mod tests;
