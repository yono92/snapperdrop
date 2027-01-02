# 023 · SnapperDrop 1.0.0 release qualification

The release branch starts at [the Preview 9 technical baseline](../022-release-verification/results.md). Version 1.0.0 identifies the code under test. The public release and the update feeds have separate controls.

## Recording

- Wake the capture thread on start, resume, stop and cancellation. Continue periodically revalidating the selected source when paused. A change that happens during revalidation must wake the next wait even if the state cycles back. The media clock excludes paused time.
- Use a 1920 × 1080 numbered source for 10 seconds, pause for 5 seconds and resume for 10 seconds. Compare decoded sequence numbers around the transition. Keep the nominal duration tolerance of 250 ms and the tighter one-frame tolerance against actual live time. Report repeated frames and missed counters separately. Retain the three-second overload guard and keep a single previous frame for static sources.
- On Linux, retain the initial PulseAudio timestamp relative to each live segment. Pad the opening gap with silence and use sample counts afterwards. Limit clock jumps to three seconds of padding. Check the first sample at a 220 ms delay and with simulated clock jumps. Verify the 100 ms sync threshold in the four ten-minute virtual-device clips with `node scripts/verify-recording-sync.mjs <directory>`.
- Test microphone and playback separately only with authorization. Count nonzero PCM before encoding, remove raw files and distinguish a padded track from a measured signal. A synthetic endurance run cannot prove device sync.

## Distribution

1. Build the Microsoft Store x64 MSIX with the registered identity and no startup task. Check the manifest, block digests, app version, executable and notices. Confirm the current version and listing in Partner Center before submitting. Keep the local test identity separate. Run `scripts/verify-windows-store.ps1 -PackagePath <msix> -IdentityPath <private-json> -Sha256 <expected-digest>` on the locally built Store package. This verifies offline structure and cannot check the latest version reserved on the service.
2. The Windows portable distribution needs the publisher's Authenticode certificate and timestamp. Verify both the staged and extracted executables. Use Developer ID Application and a Keychain notary profile on both Mac architectures. Verify the stapled ticket and Gatekeeper result. Never put credentials in the source tree.
3. Use separately installed FFmpeg in these candidates. Keep the [local GPL encoder experiment](../../docs/FFMPEG.md) out of the release and the Store submission. Review dependency notices for each target.
4. Exercise the real packaged apps, including install, upgrade and recovery, and check the user-selected permissions on physical desktops. Desktop CI covers synthetic windows and isolated package tests. Record the exact commit tested and any remaining gaps.
5. Use the [release procedure](../../docs/RELEASE.md) for the approved stable artifacts. Check the final assets and signed update manifests before switching the update feeds. Keep existing published downloads and the Preview 9 draft intact until the stable artifacts are available.

## Verification commands

Run `cargo test --locked --workspace --all-features`. With a compatible FFmpeg installation, set `SNAPPERDROP_VIDEO_SAMPLE` to an empty directory and run `cargo test --locked --all-features --lib storage::video::tests::full_hd_pause_resume -- --ignored --exact --nocapture`. Run `node scripts/verify-recording.mjs <directory>/pause-1080p.mp4` with a matching ffprobe. Use Desktop verification for the four native targets and Published Windows update in LocalTest mode on a disposable Windows runner.
