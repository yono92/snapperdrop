//! Optional audio is scoped to one recording. Close devices between segments.
use super::*;
use std::io::{Seek, SeekFrom};

#[cfg(windows)]
const BYTES_PER_SECOND: u64 = 48_000 * 4;
fn offset(elapsed: Duration) -> u64 {
    (elapsed.as_secs_f64() * 48_000.).round() as u64 * 4
}

#[derive(Default)]
pub(crate) struct Audio {
    tracks: Vec<NamedTempFile>,
    last_poll: Duration,
    pub(crate) late: bool,
    inputs: Vec<device::Input>,
    #[cfg(windows)]
    _runtime: Option<device::Runtime>,
}

impl Audio {
    #[cfg(all(test, windows))]
    pub(crate) fn signal_stats(&mut self) -> std::io::Result<(u64, bool)> {
        use std::io::Read;
        let track = self.tracks[0].as_file_mut();
        let size = track.metadata()?.len();
        track.rewind()?;
        let mut buf = [0; 4096];
        loop {
            let n = track.read(&mut buf)?;
            if n == 0 {
                return Ok((size, false));
            }
            if buf[..n].iter().any(|b| *b != 0) {
                return Ok((size, true));
            }
        }
    }
    #[cfg(test)]
    pub(crate) fn synthetic_pair(dir: &Path) -> Self {
        let mut audio = Self::default();
        for offset in [1000, 18000] {
            let mut track = staged(dir).unwrap();
            // Short test impulses, no access to the user's output or microphone.
            let mut samples = vec![0; 48000 * 4];
            samples[offset * 4 + 1] = 50;
            samples[offset * 4 + 3] = 50;
            track.write_all(&samples).unwrap();
            audio.tracks.push(track);
        }
        audio
    }
    pub(crate) fn resume(
        &mut self,
        dir: &Path,
        opt: &Options,
        elapsed: Duration,
        #[cfg(target_os = "linux")] since: std::time::Instant,
    ) -> Result<(), Code> {
        if !opt.microphone && !opt.system {
            return Ok(());
        }
        #[cfg(windows)]
        if self._runtime.is_none() {
            self._runtime = Some(device::Runtime::open()?);
        }
        for (i, system) in [false, true]
            .into_iter()
            .filter(|s| if *s { opt.system } else { opt.microphone })
            .enumerate()
        {
            if self.tracks.len() <= i {
                self.tracks.push(staged(dir)?);
            }
            let track = self.tracks[i].as_file_mut();
            track.set_len(offset(elapsed)).map_err(|_| Code::StorageFailed)?;
            track.seek(SeekFrom::End(0)).map_err(|_| Code::StorageFailed)?;
            #[cfg(target_os = "macos")]
            if system {
                continue;
            }
            #[cfg(windows)]
            let input = device::Input::open(
                system,
                opt.endpoints[system as usize]
                    .as_deref()
                    .ok_or(Code::VideoAudio)?,
            )?;
            #[cfg(unix)]
            let input = device::Input::open(
                system,
                track,
                #[cfg(target_os = "linux")]
                since,
            )?;
            self.inputs.push(input);
        }
        Ok(())
    }
    pub(crate) fn poll(&mut self, elapsed: Duration) -> Result<(), Code> {
        self.last_poll = elapsed;
        for (input, file) in self.inputs.iter_mut().zip(&mut self.tracks) {
            input.drain(file.as_file_mut(), offset(elapsed))?;
        }
        Ok(())
    }
    #[cfg(any(test, target_os = "macos"))]
    pub(crate) fn system_pcm(&mut self, samples: &[i16], at: Duration) -> Result<(), Code> {
        if samples.is_empty() {
            return Ok(());
        }
        if samples.len() > 48000 || samples.len() % 2 != 0 {
            return Err(Code::VideoAudio);
        }
        let out = self.tracks.last_mut().ok_or(Code::VideoAudio)?.as_file_mut();
        let expected = offset(at);
        let position = out.stream_position().map_err(|_| Code::StorageFailed)?;
        // Repair a discontinuity without moving a sample into a previous segment.
        let mut skip = 0;
        if expected.abs_diff(position) > offset(Duration::from_millis(5)) {
            self.late |= expected.abs_diff(position) > offset(Duration::from_millis(100));
            if expected > position {
                out.seek(SeekFrom::Start(expected))
                    .map_err(|_| Code::StorageFailed)?;
            } else {
                skip = ((position - expected) / 2).min(samples.len() as u64) as usize;
            }
        }
        let bytes = samples[skip..]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect::<Vec<_>>();
        out.write_all(&bytes).map_err(|_| Code::StorageFailed)
    }
    pub(crate) fn pause(&mut self) -> Result<(), Code> {
        if self.inputs.is_empty() {
            return Ok(());
        }
        self.inputs.clear();
        self.check_length(self.last_poll)
    }
    // Measure before the muxer pads missing PCM. Never silently hide a delayed source.
    pub(crate) fn check_length(&mut self, elapsed: Duration) -> Result<(), Code> {
        let expected = offset(elapsed);
        for track in &self.tracks {
            let actual = track.as_file().metadata().map_err(|_| Code::StorageFailed)?.len();
            self.late |= expected.abs_diff(actual) > offset(Duration::from_millis(250));
        }
        Ok(())
    }
    pub(crate) fn mux(
        mut self,
        silent: NamedTempFile,
        duration: Duration,
        format: Format,
    ) -> Result<(NamedTempFile, bool), Code> {
        if self.tracks.is_empty() {
            return Ok((silent, false));
        }
        let mut cmd = input(silent.path(), format)?;
        for track in &mut self.tracks {
            track
                .as_file()
                .set_len(offset(duration))
                .map_err(|_| Code::StorageFailed)?;
            cmd.args(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"])
                .arg(track.path());
        }
        if self.tracks.len() == 2 {
            cmd.args([
                "-filter_complex",
                "[1:a][2:a]amix=inputs=2[a]",
                "-map",
                "0:v:0",
                "-map",
                "[a]",
            ]);
        } else {
            cmd.args(["-map", "0:v:0", "-map", "1:a:0"]);
        }
        let out = staged(silent.path().parent().ok_or(Code::StorageFailed)?)?;
        run(cmd
            .args([
                "-c:v",
                "copy",
                "-c:a",
                format.audio(),
                "-b:a",
                "160k",
                "-f",
                format.mux(),
                "-y",
            ])
            .arg(out.path()))?;
        Ok((out, true))
    }
}

#[cfg(windows)]
pub(crate) use device::devices;

#[cfg(windows)]
mod device {
    use super::*;
    use windows::Win32::{Media::Audio::*, System::Com::*};
    pub(super) struct Runtime;
    impl Runtime {
        pub fn open() -> Result<Self, Code> {
            // SAFETY: the dedicated video worker balances this call after releasing its devices.
            unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
                .ok()
                .map_err(|_| Code::VideoAudio)?;
            Ok(Self)
        }
    }
    impl Drop for Runtime {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    pub(crate) fn devices(system: bool) -> Result<Vec<(String, String)>, Code> {
        use windows::Win32::{
            Devices::FunctionDiscovery::PKEY_Device_FriendlyName, System::Com::StructuredStorage::*,
        };
        let _guard = Runtime::open()?;
        // SAFETY: both strings come from COM. Free each task allocation once.
        let string = |p: windows::core::PWSTR| unsafe {
            let s = p.to_string().map_err(|_| Code::VideoAudio);
            CoTaskMemFree(Some(p.as_ptr().cast()));
            s
        };
        unsafe {
            let bad = |_| Code::VideoAudio;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(bad)?;
            let flow = if system { eRender } else { eCapture };
            let list = enumerator
                .EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)
                .map_err(bad)?;
            let default = enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .and_then(|d| d.GetId())
                .ok()
                .and_then(|p| string(p).ok());
            let mut choices = Vec::new();
            for i in 0..list.GetCount().map_err(bad)? {
                let endpoint = list.Item(i).map_err(bad)?;
                let id = string(endpoint.GetId().map_err(bad)?)?;
                let store = endpoint.OpenPropertyStore(STGM_READ).map_err(bad)?;
                let mut prop = store.GetValue(&PKEY_Device_FriendlyName).map_err(bad)?;
                let label = PropVariantToStringAlloc(&prop);
                let _ = PropVariantClear(&mut prop);
                choices.push((id, string(label.map_err(bad)?)?));
            }
            choices.sort_by_key(|(id, _)| Some(id) != default.as_ref());
            if choices.is_empty() {
                return Err(Code::VideoAudio);
            }
            Ok(choices)
        }
    }
    pub(super) struct Input {
        client: IAudioClient,
        stream: IAudioCaptureClient,
    }
    impl Input {
        pub fn open(system: bool, id: &str) -> Result<Self, Code> {
            // SAFETY: a COM apartment is active. All clients stay on this worker thread.
            unsafe {
                let bad = |_| Code::VideoAudio;
                let devices: IMMDeviceEnumerator =
                    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(bad)?;
                let name = windows::core::HSTRING::from(id);
                let endpoint = devices.GetDevice(&name).map_err(bad)?;
                let client: IAudioClient = endpoint.Activate(CLSCTX_ALL, None).map_err(bad)?;
                let pcm = WAVEFORMATEX {
                    wFormatTag: 1,
                    nChannels: 2,
                    nSamplesPerSec: 48_000,
                    nAvgBytesPerSec: BYTES_PER_SECOND as u32,
                    nBlockAlign: 4,
                    wBitsPerSample: 16,
                    cbSize: 0,
                };
                let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                    | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
                    | if system { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
                client
                    .Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 10_000_000, 0, &pcm, None)
                    .map_err(bad)?;
                let stream = client.GetService().map_err(bad)?;
                client.Start().map_err(bad)?;
                Ok(Self { client, stream })
            }
        }
        pub fn drain(&mut self, file: &mut std::fs::File, until: u64) -> Result<(), Code> {
            // SAFETY: read only the indicated number of complete stereo PCM frames
            // while the WASAPI packet is held. Silent packets need no data pointer.
            unsafe {
                let bad = |_| Code::VideoAudio;
                let queued = self.client.GetCurrentPadding().map_err(bad)? as u64 * 4;
                let position = file.stream_position().map_err(|_| Code::StorageFailed)?;
                if position + queued + BYTES_PER_SECOND / 20 < until {
                    file.seek(SeekFrom::Start(until - queued))
                        .map_err(|_| Code::StorageFailed)?;
                }
                while self.stream.GetNextPacketSize().map_err(bad)? > 0 {
                    let (mut bytes, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                    self.stream
                        .GetBuffer(&mut bytes, &mut frames, &mut flags, None, None)
                        .map_err(bad)?;
                    let len = frames as usize * 4;
                    let result = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
                        file.write_all(&vec![0; len])
                    } else if !bytes.is_null() {
                        file.write_all(std::slice::from_raw_parts(bytes, len))
                    } else {
                        Err(std::io::ErrorKind::InvalidData.into())
                    };
                    self.stream.ReleaseBuffer(frames).map_err(bad)?;
                    result.map_err(|_| Code::StorageFailed)?;
                }
            }
            Ok(())
        }
    }
    impl Drop for Input {
        fn drop(&mut self) {
            unsafe {
                let _ = self.client.Stop();
            }
        }
    }
}

#[cfg(unix)]
mod device {
    use super::*;
    // Pulse uses wall time for its first timestamp. Keep the delay between
    // entering Live and the first packet, then rely only on sample counts.
    // Bound the pad even if the system clock jumps while opening the device.
    #[cfg(target_os = "linux")]
    fn pulse_timing(start: Duration) -> String {
        format!(
            "asetpts='N/SR/TB+clip(STARTPTS-{}.{:06}/TB,0,3/TB)',aresample=48000:first_pts=0",
            start.as_secs(),
            start.subsec_micros()
        )
    }

    #[test]
    #[cfg(target_os = "linux")]
    #[ignore = "Synthetic timestamped PCM, requires FFmpeg with lavfi"]
    fn pulse_startup_offset_preserves_samples_and_bounds_clock_jumps() {
        let timing = pulse_timing(Duration::from_millis(1_800_000_000_125));
        for (first, padding) in [
            ("1800000000.345", 10_560usize), // 220 ms after Live
            ("1800000000.000", 0),           // clock moved backwards
            ("1800003600.125", 144_000),     // forward jump capped at 3 s
        ] {
            let pcm = command()
                .unwrap()
                .args([
                    "-f", "lavfi", "-i", "aevalsrc=0.25:s=48000:d=0.02",
                    "-af", &format!("asetpts=PTS+{first}/TB,{timing}"),
                    "-ac", "1", "-f", "s16le", "-",
                ])
                .stdout(Stdio::piped())
                .output()
                .unwrap();
            assert!(pcm.status.success());
            let mut samples = pcm.stdout.chunks_exact(2);
            let onset = samples.position(|s| s != [0, 0]).unwrap();
            assert!(onset.abs_diff(padding) <= 1, "{first}: {onset}");
            assert_eq!(samples.len(), 959);
            assert!(samples.all(|s| s != [0, 0]));
        }
    }

    pub(super) struct Input(Process);
    impl Input {
        pub fn open(
            system: bool,
            track: &mut std::fs::File,
            #[cfg(target_os = "linux")] since: std::time::Instant,
        ) -> Result<Self, Code> {
            let mut cmd = command()?;
            #[cfg(target_os = "macos")]
            {
                if system {
                    return Err(Code::VideoAudio);
                }
                cmd.args(["-f", "avfoundation", "-i", ":default"]);
            }
            #[cfg(target_os = "linux")]
            {
                let start = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_err(|_| Code::VideoAudio)?
                    .saturating_sub(since.elapsed());
                cmd.env("PULSE_LATENCY_MSEC", "20").args([
                    "-copyts",
                    "-wallclock",
                    "1",
                    "-f",
                    "pulse",
                    "-fragment_size",
                    "3840",
                    "-probesize",
                    "32",
                    "-analyzeduration",
                    "0",
                    "-i",
                    if system {
                        "@DEFAULT_MONITOR@"
                    } else {
                        "@DEFAULT_SOURCE@"
                    },
                    "-af",
                    &pulse_timing(start),
                ]);
            }
            let file = track.try_clone().map_err(|_| Code::StorageFailed)?;
            cmd.args([
                "-ac",
                "2",
                "-ar",
                "48000",
                "-flush_packets",
                "1",
                "-f",
                "s16le",
                "pipe:1",
            ])
            .stdout(Stdio::from(file));
            Ok(Self(Process(cmd.spawn().map_err(|_| Code::VideoAudio)?)))
        }
        pub fn drain(&mut self, _: &mut std::fs::File, _: u64) -> Result<(), Code> {
            if matches!(self.0 .0.try_wait(), Ok(None)) {
                Ok(())
            } else {
                Err(Code::VideoAudio)
            }
        }
    }
}
