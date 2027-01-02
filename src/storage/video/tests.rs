use super::*;
use image::Rgba;
#[test]
fn a_resume_during_source_validation_does_not_wait_for_the_idle_timeout() {
    let session = Session::new(1, Options::default());
    assert!(session.change(Stage::Ready));
    assert!(session.change(Stage::Live));
    assert!(session.change(Stage::Paused));
    let paused = session.snapshot();
    // The revalidation callback may outlive more than one transition.
    assert!(session.change(Stage::Live));
    assert!(session.change(Stage::Paused));
    let start = Instant::now();
    session.wait_idle(paused, Duration::from_secs(5));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn an_idle_recorder_wakes_on_start_resume_and_stop() {
    let session = Session::new(2, Options::default());
    assert!(session.change(Stage::Ready));
    for next in [Stage::Live, Stage::Live, Stage::Saving] {
        let state = session.snapshot();
        let other = session.clone();
        let worker = thread::spawn(move || {
            thread::sleep(Duration::from_millis(15));
            assert!(other.change(next));
        });
        let start = Instant::now();
        session.wait_idle(state, Duration::from_secs(5));
        assert!(start.elapsed() < Duration::from_secs(2));
        worker.join().unwrap();
        assert_eq!(session.stage(), next);
        if next == Stage::Live {
            assert!(session.change(Stage::Paused));
        }
    }
}

#[test]
fn paused_time_does_not_change_the_file_timeline() {
    let t = Instant::now();
    let mut clock = Clock {
        stage: Stage::Selecting,
        elapsed: Duration::ZERO,
        since: t,
        epoch: 0,
    };
    assert!(!clock.change(Stage::Live, t));
    assert!(clock.change(Stage::Ready, t));
    assert!(clock.change(Stage::Live, t));
    assert!(!clock.change(Stage::Live, t));
    assert!(clock.change(Stage::Paused, t + Duration::from_secs(10)));
    assert!(clock.change(Stage::Live, t + Duration::from_secs(15)));
    assert!(clock.change(Stage::Saving, t + Duration::from_secs(25)));
    assert!(!clock.change(Stage::Live, t + Duration::from_secs(26)));
    assert_eq!(frame_at(clock.elapsed(t + Duration::from_secs(30)), 30), 600);
}
#[test]
fn clicks_cannot_extend_a_selection() {
    use effects::{Overlay, Pointer};
    let mut overlay = Overlay::default();
    let mut image = RgbaImage::new(45, 30);
    let options = Options {
        clicks: true,
        ..Default::default()
    };
    let mut push = |f: &mut RgbaImage, x, left| {
        overlay.draw(
            f,
            &options,
            Duration::ZERO,
            Some(Pointer {
                x,
                left,
                ..Default::default()
            }),
            None,
        )
    };
    push(&mut image, 0, false);
    push(&mut image, -1, true);
    assert!(image.iter().all(|v| *v == 0));
    push(&mut image, 0, false);
    push(&mut image, 0, true);
    assert!(image.get_pixel(14, 0)[1] > 100);
}
#[test]
fn cancel_before_start_reads_no_pixels() {
    let session = Session::new(1, Options::default());
    session.stop();
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        session.capture(dir.path(), |_| panic!()),
        Err(Code::Cancelled)
    ));
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}
#[test]
#[ignore = "Local FFmpeg test using two generated PCM impulse tracks"]
fn mute_by_default_and_mux_only_selected_audio() {
    let dir = tempfile::tempdir().unwrap();
    let mut enc = media::Encoder::start(dir.path(), (90, 64), &Options::default()).unwrap();
    enc.push(0, RgbaImage::from_pixel(90, 64, Rgba([43, 129, 213, 255])))
        .unwrap();
    let movie = enc
        .finish(30, false, false, media::Audio::synthetic_pair(dir.path()))
        .unwrap();
    let silent = share(&movie, 0, 900, true, false).unwrap();
    let sound = share(&movie, 0, 900, true, true).unwrap();
    assert!(movie.sound && !silent.sound && sound.sound);
    let has_aac = |bytes: &[u8]| bytes.windows(4).any(|s| s == b"mp4a");
    assert!(has_aac(&sound.payload()[0]));
    assert!(!has_aac(&silent.payload()[0]));
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, Path::new(&path).join("audio-test.mp4")).unwrap();
        std::fs::write(Path::new(&path).join("muted-review.mp4"), &silent.payload()[0]).unwrap();
    }
}

// Keep the nominal movie length testable even on hosts that coalesce long
// sleeps. Measure actual transitions independently of Clock::elapsed.
fn pause_sequence(
    session: &Arc<Session>,
    segment: Duration,
    pause: Duration,
) -> thread::JoinHandle<Duration> {
    let controller = session.clone();
    thread::spawn(move || {
        while controller.stage() == Stage::Selecting {
            thread::sleep(Duration::from_millis(5));
        }
        let hold = |stage, duration: Duration| {
            assert!(controller.change(stage));
            let start = controller.snapshot().since;
            while let Some(left) = duration.checked_sub(start.elapsed()) {
                thread::sleep(left.min(Duration::from_millis(50)));
            }
            start
        };
        let start = hold(Stage::Live, segment);
        let paused = hold(Stage::Paused, pause);
        let resumed = hold(Stage::Live, segment);
        controller.stop();
        let stopped = controller.snapshot().since;
        controller.stop(); // Stopping twice must not change the timeline.
        assert!(resumed - paused >= pause);
        let first = paused - start;
        let second = stopped - resumed;
        assert!(first >= segment && second >= segment);
        eprintln!("live {first:?} + {second:?}, paused {:?}", resumed - paused);
        first + second
    })
}

fn check_live_time(session: &Session, encoded: Duration, live: Duration) {
    let frame = Duration::from_nanos(1_000_000_000u64.div_ceil(session.options.rate.fps().into()));
    assert!(
        encoded.abs_diff(live) <= frame,
        "encoded {encoded:?}, live {live:?}, tolerance {frame:?}"
    );
}

#[test]
#[ignore = "Runs local FFmpeg with synthetic frames only"]
fn recording_pipeline() {
    let dir = tempfile::tempdir().unwrap();
    media::preflight(dir.path()).unwrap();
    let session = Session::new(7, Options::default());
    let worker = pause_sequence(
        &session,
        Duration::from_millis(800),
        Duration::from_millis(400),
    );
    let movie = session
        .capture(dir.path(), |live| {
            if !live {
                return Ok(None);
            }
            let pixel = if session.elapsed().as_millis() < 800 {
                [240, 10, 10, 255]
            } else {
                [10, 10, 240, 255]
            };
            Ok(Some(RgbaImage::from_pixel(159, 89, Rgba(pixel))))
        })
        .unwrap();
    check_live_time(&session, movie.duration, worker.join().unwrap());
    assert!(movie.format != Format::Gif && !movie.sound && !movie.interrupted);
    assert!((1.5..1.85).contains(&movie.duration.as_secs_f64()));
    let start = Duration::from_millis(1000);
    let end = Duration::from_millis(1400);
    let trim = edit(&movie, start, end, Format::Mp4, Rate::Low).unwrap();
    let gif = edit(&movie, start, end, Format::Gif, Rate::High).unwrap();
    let frames = share(&movie, 100, 1450, false, true).unwrap();
    assert_eq!(frames.frames.len(), 5);
    assert!(frames.payload().iter().all(|item| item.starts_with(b"SDVF")));
    assert!(!frames.sound);
    let clip = share(&movie, 100, 1300, true, false).unwrap();
    let payload = clip.payload();
    assert_eq!(payload.len(), 1);
    assert_eq!(&payload[0][4..8], b"ftyp");
    assert_eq!(
        std::fs::read(&clip.clip.as_ref().unwrap().path).unwrap(),
        payload[0]
    );
    assert!(!clip.sound);
    assert!(share(&movie, 1100, 1000, true, false).is_err());
    assert_eq!(gif.format, Format::Gif);
    for clip in [&movie, &trim, &gif] {
        let (paths, png) = clip.delivery().unwrap();
        assert_eq!(paths.len(), 1);
        let img = image::load_from_memory(&png).unwrap().to_rgb8();
        let pixel = img.get_pixel(100, 60);
        if clip.path == movie.path {
            assert!(pixel[0] > 200);
        } else {
            assert!(pixel[2] > 200);
        }
    }
    assert!(edit(&movie, end, start, Format::Mp4, Rate::Standard).is_err());
    assert_eq!(dir.path().read_dir().unwrap().count(), 3);
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, Path::new(&path).join("synthetic.mp4")).unwrap();
        std::fs::copy(&gif.path, Path::new(&path).join("synthetic.gif")).unwrap();
        std::fs::copy(&trim.path, Path::new(&path).join("trim.mp4")).unwrap();
    }
    std::fs::write(&movie.path, b"changed").unwrap();
    assert!(matches!(movie.delivery(), Err(Code::FileUnavailable)));
}

#[test]
#[ignore = "AT-03, 25 seconds of synthetic 1080p input via the local FFmpeg executable"]
fn full_hd_pause_resume() {
    let dir = tempfile::tempdir().unwrap();
    media::preflight(dir.path()).unwrap();
    let session = Session::new(8, Options::default());
    let worker = pause_sequence(&session, Duration::from_secs(10), Duration::from_secs(5));
    // Reuse two test patterns so pixel generation does not dominate the debug build.
    let first = RgbaImage::from_raw(1920, 1080, [230, 12, 12, 255].repeat(1920 * 1080)).unwrap();
    let second = RgbaImage::from_raw(1920, 1080, [12, 12, 230, 255].repeat(1920 * 1080)).unwrap();
    let mut paused = false;
    let mut calls = 0u32;
    let movie = session
        .capture(dir.path(), |live| {
            if !live {
                paused |= session.stage() == Stage::Paused;
                return Ok(None);
            }
            let mut frame = if paused { &second } else { &first }.clone();
            // Encode a visible sequence counter, independent of the container's nominal FPS.
            calls += 1;
            for bit in 0..10 {
                let c = if calls & (1 << bit) == 0 { 0 } else { 255 };
                for y in 32..48 {
                    for x in 0..16 {
                        frame.put_pixel(x + bit * 16, y, Rgba([c, c, c, 255]));
                    }
                }
            }
            Ok(Some(frame))
        })
        .unwrap();
    check_live_time(&session, movie.duration, worker.join().unwrap());
    assert!(!movie.interrupted && !movie.sound);
    assert!(
        (movie.duration.as_secs_f64() - 20.0).abs() <= 0.25,
        "expected a 20-second sample, got {:?}",
        movie.duration
    );
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    for seconds in [0, 9, 11, 19] {
        let png = preview(&movie, Duration::from_secs(seconds)).unwrap();
        let image = image::load_from_memory(&png).unwrap().to_rgb8();
        // The scaled counter occupies the upper left of each thumbnail.
        let pixel = image.get_pixel(image.width() / 2, image.height() / 2);
        assert!(
            pixel[if seconds < 10 { 0 } else { 2 }] > 200,
            "{seconds}s {pixel:?}"
        );
    }
    eprintln!(
        "Duration {:?}, input {calls}, drops {}",
        movie.duration, movie.dropped
    );
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, Path::new(&path).join("pause-1080p.mp4")).unwrap();
    }
}

#[test]
#[ignore = "AT-05. Real-time 30 minute 1080p endurance test. Synthetic input only."]
fn continuous_half_hour() {
    if std::env::var("SNAPPERDROP_ENDURANCE").as_deref() != Ok("run") {
        return;
    }
    let temp = tempfile::tempdir().unwrap();
    media::preflight(temp.path()).unwrap();
    let session = Session::new(9, Options::default());
    let controller = session.clone();
    let worker = thread::spawn(move || {
        while controller.stage() == Stage::Selecting {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(controller.change(Stage::Live));
        for minute in 1..=30 {
            let target = Duration::from_secs(minute * 60);
            thread::sleep(target.saturating_sub(controller.elapsed()));
            eprintln!("minute {minute}: {:?}", controller.elapsed());
            if controller.stage() != Stage::Live {
                break;
            }
        }
        controller.stop();
    });
    let mut frame = RgbaImage::from_raw(1920, 1080, [20, 100, 180, 255].repeat(1920 * 1080)).unwrap();
    let mut calls = 0u32;
    let movie = session
        .capture(temp.path(), |live| {
            if !live {
                return Ok(None);
            }
            calls += 1;
            for bit in 0..16 {
                let c = if calls & (1 << bit) == 0 { 0 } else { 255 };
                for y in 32..48 {
                    for x in 0..16 {
                        frame.put_pixel(bit * 16 + x, y, Rgba([c, c, c, 255]));
                    }
                }
            }
            Ok(Some(frame.clone()))
        })
        .unwrap();
    worker.join().unwrap();
    eprintln!(
        "time {:?}, samples {calls}, bytes {}, dropped {}",
        movie.duration,
        movie.bytes(),
        movie.dropped
    );
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, Path::new(&path).join("endurance.mp4")).unwrap();
    }
    assert!(!movie.interrupted && !movie.sound);
    assert!((movie.duration.as_secs_f64() - 1800.).abs() <= 0.25);
    for second in [0, 900, 1799] {
        let png = preview(&movie, Duration::from_secs(second)).unwrap();
        assert!(image::load_from_memory(&png).is_ok());
    }
}

#[test]
fn effects_are_scoped_to_edges_focus_lifetime_and_target() {
    use effects::*;
    let mut opts = Options {
        clicks: true,
        navigation: true,
        ..Default::default()
    };
    let mut overlay = Overlay::default();
    let pointer = |left, right| {
        Some(Pointer {
            x: 45,
            y: 45,
            left,
            right,
        })
    };
    let focus = |gesture| Some(Focus { id: 7, gesture });
    let blank = RgbaImage::from_pixel(360, 180, Rgba([0, 0, 0, 255]));
    let render = |o: &mut Overlay, opts: &Options, t, p, f| {
        let mut image = blank.clone();
        o.draw(&mut image, opts, Duration::from_millis(t), p, f);
        image
    };
    assert_eq!(render(&mut overlay, &opts, 1, pointer(true, false), None), blank);
    render(&mut overlay, &opts, 10, pointer(false, false), None);
    let single = render(&mut overlay, &opts, 12, pointer(true, false), None);
    assert!(single.get_pixel(59, 45)[1] > 100);
    assert_eq!(single.get_pixel(50, 45)[1], 0);
    render(&mut overlay, &opts, 60, pointer(false, false), None);
    let double = render(&mut overlay, &opts, 100, pointer(true, false), None);
    assert!(double.get_pixel(50, 45)[1] > 100);
    assert!(double.get_pixel(59, 45)[1] > 100);
    assert_eq!(
        render(&mut overlay, &opts, 900, pointer(true, false), None),
        blank
    );
    let right = render(&mut overlay, &opts, 950, pointer(false, true), None);
    assert!(right.get_pixel(59, 45)[0] > right.get_pixel(59, 45)[1]);
    for anchor in [Rate::Low, Rate::Standard, Rate::High] {
        let mut overlay = Overlay::default();
        opts.style.anchor = anchor;
        let first = render(&mut overlay, &opts, 0, None, focus(Some(Gesture::Copy)));
        let x = anchor.choose(18, 180, 342);
        assert!(first.get_pixel(x, 150)[2] > 0);
        assert_eq!(first, render(&mut overlay, &opts, 900, None, focus(None)));
        assert_eq!(render(&mut overlay, &opts, 1000, None, focus(None)), blank);
        render(&mut overlay, &opts, 1100, None, focus(Some(Gesture::Tab)));
        assert_eq!(render(&mut overlay, &opts, 1110, None, None), blank);
        render(&mut overlay, &opts, 1200, None, focus(Some(Gesture::Paste)));
        assert_eq!(
            render(
                &mut overlay,
                &opts,
                1201,
                None,
                Some(Focus { id: 8, gesture: None })
            ),
            blank
        );
    }
    opts.cursor = true;
    let p = pointer(false, false);
    let cursor = render(&mut Overlay::default(), &opts, 0, p, None);
    assert_ne!(cursor, blank);
    opts.style.tint = Rate::High;
    opts.style.size = Rate::Low;
    opts.style.opacity = Rate::Low;
    assert_ne!(cursor, render(&mut Overlay::default(), &opts, 0, p, None));
    assert_eq!(
        render(
            &mut Overlay::default(),
            &Options::default(),
            0,
            p,
            focus(Some(Gesture::Copy))
        ),
        blank
    );
}

// The final flush only pads a bounded interval. A 4.1 s review must still
// succeed when the source was a single static frame over 4.75 s of sound.
fn check_static_audio(mut enc: media::Encoder, audio: media::Audio) {
    enc.fill(143).unwrap();
    let movie = enc.finish(143, false, false, audio).unwrap();
    assert!(movie.sound);
    assert!(share(&movie, 0, 4100, true, true).unwrap().sound);
}

#[test]
#[ignore = "Local FFmpeg, synthetic image and PCM only"]
fn static_audio_review_includes_the_last_second() {
    let dir = tempfile::tempdir().unwrap();
    let mut enc = media::Encoder::start(dir.path(), (320, 180), &Options::default()).unwrap();
    enc.push(0, RgbaImage::from_pixel(320, 180, Rgba([12, 100, 80, 255])))
        .unwrap();
    check_static_audio(enc, media::Audio::synthetic_pair(dir.path()));
    dir.close().unwrap();
}

#[test]
#[ignore = "Device enumeration only. Never starts a capture stream."]
#[cfg(windows)]
fn windows_audio_devices() {
    for system in [false, true] {
        let devices = devices(system).unwrap();
        eprintln!("system={system}: {} active devices", devices.len());
        for (id, name) in devices {
            assert!(!id.is_empty() && !name.is_empty());
        }
    }
}

#[test]
#[ignore = "Requires explicit consent. Up to 5 seconds per requested local input, temp files only."]
#[cfg(windows)]
fn windows_local_audio_smoke() {
    let Ok(request) = std::env::var("SNAPPERDROP_TEST_AUDIO") else {
        return;
    };
    assert!(matches!(request.as_str(), "system" | "microphone" | "both"));
    for system in [true, false] {
        if (system && request == "microphone") || (!system && request == "system") {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        let mut opt = Options {
            microphone: !system,
            system,
            ..Default::default()
        };
        opt.endpoints[system as usize] = Some(
            devices(system)
                .unwrap()
                .first()
                .expect("no active device")
                .0
                .clone(),
        );
        let mut audio = media::Audio::default();
        let mut enc = media::Encoder::start(dir.path(), (320, 180), &opt).unwrap();
        let frame = RgbaImage::from_pixel(320, 180, Rgba([12, 100, 80, 255]));
        enc.push(0, frame).unwrap();
        let start = Instant::now();
        audio.resume(dir.path(), &opt, Duration::ZERO).unwrap();
        while start.elapsed() < Duration::from_millis(4750) {
            audio.poll(start.elapsed()).unwrap();
            thread::sleep(Duration::from_millis(5));
        }
        audio.pause().unwrap();
        let (bytes, has_signal) = audio.signal_stats().unwrap();
        eprintln!("system={system}, PCM bytes {bytes}, nonzero input {has_signal}");
        check_static_audio(enc, audio);
        dir.close().unwrap();
        eprintln!("system={system}, PCM bytes {bytes}, nonzero signal {has_signal}, AAC encoded, temp files removed");
    }
}

#[test]
#[cfg(target_os = "linux")]
#[ignore = "Synthetic PulseAudio null sinks only, private Linux laboratory"]
fn isolated_pulse_audio() {
    let Ok(socket) = std::env::var("SNAPPERDROP_PULSE_LAB") else {
        return;
    };
    assert!(socket.starts_with("unix:/tmp/snapper-recording.") && socket.ends_with("/run/pulse-lab"));
    assert_eq!(std::env::var("PULSE_SERVER").unwrap(), socket);
    let path = std::path::PathBuf::from(std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE").unwrap());
    for (name, microphone, system) in [("mic", true, false), ("output", false, true), ("mix", true, true)] {
        let temp = tempfile::tempdir().unwrap();
        let session = Session::new(
            1,
            Options {
                microphone,
                system,
                ..Default::default()
            },
        );
        let ctl = session.clone();
        let worker = thread::spawn(move || {
            while ctl.stage() == Stage::Selecting {
                thread::sleep(Duration::from_millis(5));
            }
            assert!(ctl.change(Stage::Live));
            thread::sleep(Duration::from_secs(4));
            assert!(ctl.change(Stage::Paused));
            thread::sleep(Duration::from_secs(1));
            assert!(ctl.change(Stage::Live));
            thread::sleep(Duration::from_secs(4));
            ctl.stop();
        });
        let movie = session
            .capture(temp.path(), |live| {
                Ok(live.then(|| RgbaImage::from_pixel(96, 64, Rgba([23, 56, 110, 255]))))
            })
            .unwrap();
        worker.join().unwrap();
        assert!(movie.sound && !movie.interrupted);
        std::fs::copy(&movie.path, path.join(format!("pulse-{name}.mp4"))).unwrap();
        assert!(!movie.audio_late, "delayed virtual input: {name}");
        let pcm = std::process::Command::new(std::env::var_os("SNAPPERDROP_FFMPEG").unwrap())
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(&movie.path)
            .args(["-vn", "-ac", "2", "-ar", "48000", "-f", "s16le", "-"])
            .output()
            .unwrap();
        assert!(pcm.status.success());
        // The isolated microphone emits only on the left, the isolated monitor only on the right.
        for (side, expect) in [(0, microphone), (2, system)] {
            for half in 0..16 {
                let samples = &pcm.stdout[half * 96000..(half + 1) * 96000];
                let present = samples
                    .chunks_exact(4)
                    .any(|s| i16::from_le_bytes([s[side], s[side + 1]]).unsigned_abs() > 300);
                assert_eq!(present, expect, "{name}, channel {side}, half-second {half}");
            }
        }
    }
}

#[test]
#[ignore = "AT-10 demonstration. Generated shapes and semantic gestures only."]
fn render_input_effects() {
    use effects::*;
    let temp = tempfile::tempdir().unwrap();
    let options = Options {
        clicks: true,
        navigation: true,
        cursor: true,
        ..Default::default()
    };
    let mut encoder = media::Encoder::start(temp.path(), (800, 440), &options).unwrap();
    let mut overlay = Overlay::default();
    let background = RgbaImage::from_fn(800, 440, |x, y| {
        let mut rgb = [20 + (x / 36) as u8, 32 + (y / 11) as u8, 59 + (x / 26) as u8, 255];
        for index in 0..3i32 {
            let dx = x as i32 - (180 + 220 * index);
            let dy = y as i32 - 176;
            let a = (dx.abs() - 68).max(0);
            let b = (dy.abs() - 55).max(0);
            if a * a + b * b < 18 * 18 {
                rgb = [243, 247, 252, 255];
            }
            let ink = [43, 64, 86, 255];
            let border = |u: i32, v: i32| u.abs() <= 21 && v.abs() <= 24 && (u.abs() >= 18 || v.abs() >= 21);
            match index {
                0 if border(dx + 6, dy + 5) || border(dx - 5, dy - 6) => rgb = ink,
                1 if border(dx, dy + 3)
                    || (dx.abs() < 10 && (dy + 20).abs() < 5)
                    || (dx.abs() < 13 && (dy + 4).abs() % 10 < 3 && dy.abs() < 13) =>
                {
                    rgb = ink
                }
                2 if (dx * dx + dy * dy >= 410 && dx * dx + dy * dy <= 620 && (dx > 0 || dy < 0))
                    || ((dx + 20).abs() < 11 && (dy + 5).abs() < 11 && (dx + 20).abs() < (dy + 17) / 2) =>
                {
                    rgb = ink
                }
                _ => {}
            }
        }
        Rgba(rgb)
    });
    let mut preview = None;
    for n in 0..180u64 {
        let part = (n / 60) as i32;
        let offset = n % 60;
        let t = (offset as f32 / 17.).min(1.);
        let slide = (220. * (1. - (t * t * (3. - 2. * t)))) as i32;
        let pointer = Pointer {
            x: 196 + 220 * part - slide,
            y: 192 + slide / 2,
            left: part != 2 && ((18..21).contains(&offset) || part == 1 && (24..27).contains(&offset)),
            right: part == 2 && (18..21).contains(&offset),
        };
        let gesture = (22..28)
            .contains(&offset)
            .then_some([Gesture::Copy, Gesture::Paste, Gesture::Undo][part as usize]);
        let mut frame = background.clone();
        overlay.draw(
            &mut frame,
            &options,
            Duration::from_millis(n * 1000 / 30),
            Some(pointer),
            Some(Focus { id: 1, gesture }),
        );
        if n == 93 {
            preview = Some(frame.clone());
        }
        encoder.push(n, frame).unwrap();
    }
    let movie = encoder
        .finish(180, false, false, media::Audio::default())
        .unwrap();
    assert_eq!(movie.duration, Duration::from_secs(6));
    let png = video_frame(&movie, 3100);
    assert!(png.pixels().any(|p| p[1] > 150 && p[0] < 100));
    if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
        std::fs::copy(&movie.path, Path::new(&path).join("effects.mp4")).unwrap();
        preview
            .unwrap()
            .save(Path::new(&path).join("effects.png"))
            .unwrap();
    }
    fn video_frame(movie: &Movie, ms: u64) -> image::RgbImage {
        let bytes = super::preview(movie, Duration::from_millis(ms)).unwrap();
        image::load_from_memory(&bytes).unwrap().into_rgb8()
    }
}

#[test]
#[ignore = "AT-08. Nine real-time, one-minute synthetic recordings at 640 x 360"]
fn rate_quality_matrix() {
    if std::env::var("SNAPPERDROP_MATRIX").as_deref() != Ok("run") {
        return;
    }
    for rate in [Rate::Low, Rate::Standard, Rate::High] {
        for quality in [Rate::Low, Rate::Standard, Rate::High] {
            let temp = tempfile::tempdir().unwrap();
            let opts = Options {
                rate,
                quality,
                ..Default::default()
            };
            let session = Session::new(1, opts);
            let ctl = session.clone();
            let mut seq = 0u32;
            let bg = RgbaImage::from_fn(640, 360, |x, y| {
                let pattern = ((x * 31 + y * 47) ^ (x * y * 41)) as u8;
                Rgba([pattern / 4 + 24, ((x + y) / 5) as u8, pattern / 3 + 128, 255])
            });
            let worker = thread::spawn(move || {
                while ctl.stage() == Stage::Selecting {
                    thread::sleep(Duration::from_millis(5));
                }
                assert!(ctl.change(Stage::Live));
                thread::sleep(Duration::from_secs(60));
                ctl.stop();
            });
            let movie = session
                .capture(temp.path(), |live| {
                    if !live {
                        return Ok(None);
                    }
                    seq += 1;
                    let mut frame = bg.clone();
                    for (x, y, p) in frame.enumerate_pixels_mut() {
                        if (x + seq * 5) % 640 < 140 && (y + seq * 3) % 360 < 110 {
                            *p = Rgba([((x * y + seq * 13) % 256) as u8, 182, 185, 255]);
                        }
                    }
                    for bit in 0..12 {
                        let c = if seq & (1 << bit) == 0 { 0 } else { 255 };
                        for y in 32..48 {
                            for x in 0..16 {
                                frame.put_pixel(bit * 16 + x, y, Rgba([c, c, c, 255]));
                            }
                        }
                    }
                    Ok(Some(frame))
                })
                .unwrap();
            worker.join().unwrap();
            eprintln!(
                "{} fps, crf {}, {:?}, {} samples, {} bytes, drops {}",
                rate.fps(),
                quality.crf(),
                movie.duration,
                seq,
                movie.bytes(),
                movie.dropped
            );
            if let Some(path) = std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE") {
                std::fs::copy(
                    &movie.path,
                    Path::new(&path).join(format!("matrix-{}-{}.mp4", rate.fps(), quality.crf())),
                )
                .unwrap();
            }
            assert!(!movie.interrupted);
            assert!((movie.duration.as_secs_f64() - 60.).abs() < 0.25);
        }
    }
}

// Paired wall-clock flashes and sound impulses on private virtual devices only.
#[test]
#[cfg(target_os = "linux")]
#[ignore = "AT-07. Requires an isolated PulseAudio server and timed signals over ten minutes"]
fn isolated_pulse_sync() {
    let Ok(socket) = std::env::var("SNAPPERDROP_PULSE_LAB") else {
        return;
    };
    if std::env::var("SNAPPERDROP_SYNC").as_deref() != Ok("run") {
        return;
    }
    assert!(socket.starts_with("unix:/tmp/snapper-recording.") && socket.ends_with("/run/pulse-lab"));
    assert_eq!(std::env::var("PULSE_SERVER").unwrap(), socket);
    let path = std::path::PathBuf::from(std::env::var_os("SNAPPERDROP_VIDEO_SAMPLE").unwrap());
    let configs = [
        ("silent", false, false),
        ("mic", true, false),
        ("output", false, true),
        ("mix", true, true),
    ];
    thread::scope(|scope| {
        for (name, microphone, system) in configs {
            let dest = path.join(format!("sync-{name}.mp4"));
            scope.spawn(move || {
                let temp = tempfile::tempdir().unwrap();
                let session = Session::new(
                    1,
                    Options {
                        microphone,
                        system,
                        ..Default::default()
                    },
                );
                let ctl = session.clone();
                let worker = thread::spawn(move || {
                    while ctl.stage() == Stage::Selecting {
                        thread::sleep(Duration::from_millis(5));
                    }
                    assert!(ctl.change(Stage::Live));
                    thread::sleep(Duration::from_secs(300));
                    assert!(ctl.change(Stage::Paused));
                    thread::sleep(Duration::from_millis(1250));
                    assert!(ctl.change(Stage::Live));
                    thread::sleep(Duration::from_secs(300));
                    ctl.stop();
                });
                let dark = RgbaImage::from_pixel(160, 90, Rgba([16, 16, 16, 255]));
                let light = RgbaImage::from_pixel(160, 90, Rgba([232, 232, 232, 255]));
                let movie = session
                    .capture(temp.path(), |live| {
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap();
                        Ok(live.then(|| {
                            if now.subsec_millis() < 200 {
                                light.clone()
                            } else {
                                dark.clone()
                            }
                        }))
                    })
                    .unwrap();
                worker.join().unwrap();
                std::fs::copy(&movie.path, dest).unwrap();
                eprintln!(
                    "{name}: {:?}, delayed audio={}, delayed video={}",
                    movie.duration, movie.audio_late, movie.dropped
                );
                assert!(!movie.interrupted && !movie.audio_late);
                assert_eq!(movie.sound, microphone || system);
                assert!((movie.duration.as_secs_f64() - 600.0).abs() < 0.15);
            });
        }
    });
}

#[test]
#[ignore = "Local generated pixels and synthetic audio only"]
fn webm_record_export_and_safe_share() {
    let dir = tempfile::tempdir().unwrap();
    let opt = Options {
        format: Format::WebM,
        system: true,
        ..Default::default()
    };
    assert_eq!(media::codec::probe(dir.path(), &opt).unwrap(), "libvpx-vp9");
    let mut enc = media::Encoder::start(dir.path(), (159, 89), &opt).unwrap();
    for i in 0..60 {
        enc.push(
            i,
            RgbaImage::from_pixel(159, 89, image::Rgba([i as u8 * 3, 70, 95, 255])),
        )
        .unwrap();
    }
    let mut audio = media::Audio::synthetic_pair(dir.path());
    assert!(audio.system_pcm(&[1], Duration::ZERO).is_err());
    audio
        .system_pcm(&[1800, -1800], Duration::from_millis(1100))
        .unwrap();
    let web = enc.finish(60, false, false, audio).unwrap();
    assert!(web.sound && web.format == Format::WebM);
    assert_eq!(&std::fs::read(&web.path).unwrap()[..4], &[26, 69, 223, 163]);
    let range = (Duration::from_millis(200), Duration::from_millis(1450));
    let mp4 = edit(&web, range.0, range.1, Format::Mp4, Rate::Standard).unwrap();
    let clip = edit(&mp4, Duration::ZERO, mp4.duration, Format::WebM, Rate::Low).unwrap();
    assert_eq!(clip.path.extension().unwrap(), "webm");
    assert_eq!(clip.delivery().unwrap().0, vec![clip.path.clone()]);
    assert!(preview(&clip, Duration::from_millis(600)).is_ok());
    let share = share(&web, 200, 1450, true, false).unwrap();
    assert!(!share.sound);
    assert_eq!(&share.payload()[0][4..8], b"ftyp");
    web.verify().unwrap();
}
#[test]
#[ignore = "Synthetic local encoder round trip only"]
fn encoder_auto_probe_and_record() {
    let dir = tempfile::tempdir().unwrap();
    let opt = Options {
        mode: Mode::Auto,
        ..Default::default()
    };
    let session = Session::new(177, opt);
    session.prepare(dir.path()).unwrap();
    let mut encoder = media::Encoder::start(dir.path(), (640, 360), &session.options).unwrap();
    encoder
        .push(
            0,
            RgbaImage::from_pixel(640, 360, image::Rgba([123, 200, 79, 255])),
        )
        .unwrap();
    let movie = encoder.finish(30, false, false, Default::default()).unwrap();
    assert_eq!(movie.codec, *session.options.encoder.get().unwrap());
    eprintln!("Round trip encoder {}", movie.codec);
}

#[test]
#[ignore = "Synthetic 20 s MP4 and WebM, decode and inspect the entire trim"]
fn webm_trim_has_no_frames_from_outside_the_range() {
    let dir = tempfile::tempdir().unwrap();
    for format in [Format::Mp4, Format::WebM] {
        let opt = Options {
            format,
            ..Default::default()
        };
        let mut encoder = media::Encoder::start(dir.path(), (160, 90), &opt).unwrap();
        let fps = u64::from(opt.rate.fps());
        for (second, color) in [
            (0, [230, 10, 10, 255]),
            (5, [10, 230, 10, 255]),
            (12, [10, 10, 230, 255]),
        ] {
            encoder
                .push(second * fps, RgbaImage::from_pixel(160, 90, Rgba(color)))
                .unwrap();
        }
        encoder.fill(20 * fps).unwrap();
        let source = encoder
            .finish(20 * fps, false, false, Default::default())
            .unwrap();
        let clip = edit(
            &source,
            Duration::from_secs(5),
            Duration::from_secs(12),
            Format::WebM,
            Rate::Standard,
        )
        .unwrap();
        assert!(!clip.sound);
        let output = media::command()
            .unwrap()
            .arg("-i")
            .arg(&clip.path)
            .args([
                "-vf",
                "scale=2:2",
                "-pix_fmt",
                "rgb24",
                "-f",
                "rawvideo",
                "pipe:1",
            ])
            .stdout(std::process::Stdio::piped())
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout.len() as u64, 7 * fps * 12);
        for px in output.stdout.chunks_exact(3) {
            assert!(px[0] < 50 && px[1] > 180 && px[2] < 50, "Outside range: {px:?}");
        }
        source.verify().unwrap();
        eprintln!("{format:?} to WebM: {} green frames", output.stdout.len() / 12);
    }
}

#[test]
#[ignore = "Compare verified local encoders using the same generated 1080p frames"]
fn compare_encoder_throughput() {
    let dir = tempfile::tempdir().unwrap();
    for mode in [Mode::Software, Mode::Auto] {
        let session = Session::new(
            1,
            Options {
                mode,
                ..Default::default()
            },
        );
        session.prepare(dir.path()).unwrap();
        let now = Instant::now();
        let mut enc = media::Encoder::start(dir.path(), (1920, 1080), &session.options).unwrap();
        let mut frame = RgbaImage::from_pixel(1920, 1080, Rgba([12, 60, 220, 255]));
        for slot in 0..90 {
            for y in 220..700 {
                for x in 12 * slot..12 * slot + 90 {
                    frame.put_pixel(x, y, Rgba([220, 127, 30, 255]));
                }
            }
            enc.push(slot.into(), frame.clone()).unwrap();
        }
        let movie = enc.finish(90, false, false, Default::default()).unwrap();
        let elapsed = now.elapsed();
        assert_eq!(movie.duration, Duration::from_secs(3));
        assert!(preview(&movie, Duration::from_secs(2)).is_ok());
        eprintln!(
            "1080p fixture {} in {:.3}s, {} bytes",
            movie.codec,
            elapsed.as_secs_f64(),
            movie.bytes()
        );
    }
}
