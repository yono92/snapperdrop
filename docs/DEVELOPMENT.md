# Building SnapperDrop

Preview 7 provides Windows 11 x64 and experimental Linux x64 ZIPs. See [macOS and Linux](#macos-and-linux-development) for host requirements and development builds.

## Windows

Install Rust 1.94 or later and a matching Windows linker. The preview uses the GNU toolchain with `windres` on PATH. MSVC builds need `rc.exe` from the Windows SDK on PATH. [build.rs](../build.rs) embeds the multi-size [icon](../icons/SnapperDrop.ico) and Cargo version in the executable. Run these commands at the repository root.

```powershell
cargo run --locked
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Quit other versions from the tray before testing. The default action opens the most recent card. Use `--capture` to open the picker or `--recent` to show the card. Debug builds accept `--fixtures=3` for a synthetic drag test.

For the complete suite, use a Windows desktop with graphics support and the [local FFmpeg dependencies](RECORDING.md#local-requirements). The ignored tests draw synthetic cards in both languages, capture two overlapping test windows and temporarily register Ctrl + Alt + Shift + F5 and F6. They do not read user applications. Run them serially.

```powershell
cargo test --locked --all-features -- --include-ignored --test-threads=1 --skip windows_local_audio_smoke --skip published_windows_restart --skip local_ocr_process
```

The renderer writes images under `artifacts/009-windows/{en,ko}` and `artifacts/010-windows/{en,ko}`. Keep user screenshots out of fixtures. See [platform checks and next steps](ROADMAP.md) and the [release checklist](RELEASE.md).

## Release readiness checks

- Follow [FFmpeg packaging](FFMPEG.md) to exercise the two local Windows Media candidates. The standard ZIP and Store package use the external encoder. The Windows media smoke test also decodes both generated PCM impulses after AAC encoding and inspects the muted review.
- Use the manual **Published Windows update** workflow with both published versions to check restart and recovery. Select `local_msix` to exercise package deployment on a disposable hosted Windows VM instead. That job creates a non-exportable test key for the LocalTest identity and removes its temporary certificate. It does not use the Store identity or produce release assets.
- On a Linux Wayland session with Python 3 and PyGObject, run `python3 scripts/check-screencast-session.py`. It creates a portal session, declares the monitor source type and closes the session before Start. Verify consent, revocation, real capture and transfer separately on each desktop.
- On Linux run `bash scripts/test-accessibility-linux.sh /absolute/path/to/snapperdrop`. Install Python 3 with pyatspi, GTK 3, AT-SPI, Xvfb, xauth, xdotool, dbus-run-session, fonts and a working Vulkan driver. It opens a private X11 display, checks a GTK positive control and measures four scale factors. A missing accessible button fails the test. The test checks keyboard focus, language selection and translated button labels. It uses the private session's accessibility bus and does not dump user content.
- For the real-time synthetic Windows endurance test, set `SNAPPERDROP_ENDURANCE=run` and `SNAPPERDROP_VIDEO_SAMPLE` to an existing empty directory, then run `cargo test --locked --release --lib storage::video::tests::continuous_half_hour -- --exact --ignored --nocapture`. Verify the resulting file with `node scripts/verify-recording.mjs <directory>/endurance.mp4`. The verifier needs ffprobe alongside FFmpeg or an explicit `SNAPPERDROP_FFPROBE`. Avoid relinking the same test executable while it runs.

## Preview 9 verification

Start with `cargo test --locked --workspace --all-features`. The desktop workflow runs this on pull requests, main and the weekly schedule. Desktop transfers, private PipeWire, package checks and Windows codec tests run outside pull requests. The Mac SDK test feeds generated BGRA and timestamped PCM through the native adapter. Device acceptance is separate. Do not run every ignored test on a personal desktop.

The following checks use generated data. Set `SNAPPERDROP_FFMPEG` to an absolute path with H.264, VP9, AAC and Opus support. The render matrix also needs a graphics backend and writes 2× samples under `artifacts/020`.

```sh
cargo test --locked --all-features --lib support_dpi_matrix -- --ignored
cargo test --locked --all-features --lib webm_ -- --ignored --test-threads=1
cargo test --locked --all-features --lib compare_encoder_throughput -- --ignored --nocapture
```

On x86-64 Linux, use an empty destination and a trusted unmodified AppImage type-2 runtime. The packaging script pins asset 657374641 by SHA-256. Install Python 3, squashfs-tools, desktop-file-utils and dpkg. The isolated installation test ignores dependency resolution in its temporary root. Also test a normal package installation in a fresh VM before distribution.

```sh
cargo run --locked --features release-tools --bin snapper-release -- pack linux-x64 --candidate
bash scripts/package-linux.sh artifacts/candidates/0.1.0-preview.9/linux-x64 /path/to/runtime-x86_64 artifacts/preview9-linux
SNAPPERDROP_X11_TEST=1 bash scripts/test-linux-packages.sh artifacts/preview9-linux
SNAPPERDROP_WEBM_TEST=1 bash scripts/test-recording-linux.sh
```

The optional X11 check needs Xvfb, xauth, dbus-run-session, xdotool, fonts and a working Vulkan backend. It uses a temporary home to exercise the first launch, diagnostic export failure and retry, an older settings version, a newer settings version and a corrupt file. To test an extracted ZIP directly, run `bash scripts/test-support-linux.sh /path/to/snapperdrop`.

The scripts create test candidates. Before public release, review bundled notices and runtime redistribution, verify installation, access permissions and upgrades on clean machines and follow [the release checklist](RELEASE.md). See [020 results](../specs/020-production-readiness/results.md) for exclusions.

## Recording tests

Use a local FFmpeg build with libx264, AAC, PNG and GIF support. Set `SNAPPERDROP_FFMPEG` to its absolute path if needed. The verification scripts use Node and ffprobe alongside FFmpeg. Set `SNAPPERDROP_FFPROBE` if they live in different directories.

### Synthetic media and endurance

Create a fresh directory for each run. These commands exclude the physical audio test, even if a previous shell left the opt-in variable set. The short suite includes 10 seconds of video, a five-second pause and 10 seconds of video. Other cases exercise static-frame audio review, silent export, trim, GIF, pointer effects and shortcut badges.

```powershell
$env:SNAPPERDROP_VIDEO_SAMPLE = (New-Item -ItemType Directory -Path "artifacts/recording-$([guid]::NewGuid())").FullName
cargo test --locked --release --lib storage::video::tests -- --include-ignored --test-threads=1 --nocapture --skip windows_local_audio_smoke --skip isolated_pulse --skip continuous_half_hour --skip rate_quality_matrix
node scripts/verify-recording.mjs "$env:SNAPPERDROP_VIDEO_SAMPLE/pause-1080p.mp4"
cargo test --locked --features card-preview --lib preview_video_story -- --ignored --test-threads=1
cargo test --locked --test mcp_stdio
```

The optional runs take approximately 39 minutes in sequence. The [decoder](../scripts/verify-recording.mjs) checks the codec, geometry, frame rate, duration, frame count and the visible binary counter in every frame. It reports repeated frames and fails if the effective rate is outside ±5%. These tests measure the encoder with generated frames. Measure desktop acquisition separately.

```powershell
try {
  $env:SNAPPERDROP_ENDURANCE = "run"
  cargo test --locked --release --lib continuous_half_hour -- --ignored --nocapture
  node scripts/verify-recording.mjs "$env:SNAPPERDROP_VIDEO_SAMPLE/endurance.mp4"
  $env:SNAPPERDROP_MATRIX = "run"
  cargo test --locked --release --lib rate_quality_matrix -- --ignored --nocapture
  $samples = Get-ChildItem -LiteralPath $env:SNAPPERDROP_VIDEO_SAMPLE -Filter "matrix-*.mp4" | Select-Object -ExpandProperty FullName
  if (@($samples).Count -ne 9) { throw "Incomplete recording matrix" }
  node scripts/verify-recording.mjs @samples
} finally {
  Remove-Item Env:SNAPPERDROP_ENDURANCE, Env:SNAPPERDROP_MATRIX -ErrorAction SilentlyContinue
}
```

### Desktop integration

- **Windows**. Run `cargo test --locked --lib shell_folder_accepts_video -- --ignored` to exercise a temporary folder's Shell drop target. With `SNAPPERDROP_WGC_MOVIE=run`, `cargo test --locked --lib occluded_synthetic_window -- --ignored --nocapture` also records the covered test window through Windows Graphics Capture, pauses for one second, then checks the decoded MP4 on both sides of the pause. It needs an interactive desktop. The picker and a physical drag still need separate checks.
- **macOS**. In [Desktop verification](../.github/workflows/desktop.yml), enable `mac_tests_only` to run on Apple Silicon and Intel without uploading packages. The [native fixture](../tests/macos-recording.m) passes a padded Core Video buffer through the ScreenCaptureKit delegate. Select one architecture with `mac_test_arch` to retry just one host. The jobs check host architecture, run tests, open an app card and encode synthetic clips. Intel uses a checksum-pinned FFmpeg executable from the imageio-ffmpeg 0.6.0 wheel in the runner's temporary directory. This executable stays out of the app package. The [numbered window](../tests/macos-window.m) checks 60 frames spanning a stop and restart. Inspect the logged source to distinguish a ScreenCaptureKit run from a fallback. Enable `mac_candidates` for optional one-day ZIP artifacts with signature, architecture, checksum and MCP checks. These tests do not change recording or accessibility permissions.
- **Linux X11**. Run `bash scripts/test-recording-linux.sh` under an unprivileged account with Xvfb, xauth, dbus-run-session, xdotool, Firefox, Thunar, coreutils and FFmpeg. The script uses a private display, a fresh offline browser profile and a local [drop receiver](../tests/video-drop.html). It checks one MP4 by SHA-256 in Firefox and compares the copy in Thunar byte for byte. Use the printed temporary directory to inspect generated samples. With Python 3, GTK 3 and the AT-SPI bridge installed, set `SNAPPERDROP_GTK_CHECK=run` to exercise Ctrl+C in a real GTK button, entry and password control. The test decodes the saved MP4 and checks badge pixels after focus changes.
- **Wayland media**. Run `cargo test --locked --lib wayland_synthetic_png_crop_and_resume -- --ignored` with GStreamer videotestsrc, videoconvert, pngenc and FFmpeg installed. This uses a generated stream. For a separate transport test run `bash scripts/test-pipewire.sh` with PipeWire tools and headers, a C compiler, pkg-config, Python 3 and the GStreamer PipeWire plugin. The script creates a private graph with a synthetic video driver, connects twice and checks cropped pixels on both connections. Check the real portal chooser and revocation separately on GNOME and Plasma.
- **Windows Shell and controls**. With a stationary pointer in a disposable desktop session, set `SNAPPERDROP_OLE_FIXTURE=run` for `cargo test --locked --all-features --lib shell_folder_accepts_video -- --ignored --nocapture`. A temporary non-activating surface at the pointer registers a Shell folder and tests copy and cancel through DoDragDrop. Unset the flag afterwards. With `SNAPPERDROP_STORE_VIDEO=run`, the `preview_video_story` test also renders Korean and English screenshots in `artifacts/009-windows/{ko,en}/store` at 1440 pixels wide. Run `cargo test --locked --all-features --lib native_button_and_editable_controls -- --ignored --nocapture` to check three native accessibility providers and render a synthetic Ctrl+C. Neither test sends keyboard or pointer events.
- **Linux virtual audio**. Install PulseAudio, pactl, pacat and Python 3. Prefix that script with `SNAPPERDROP_VIRTUAL_AUDIO=run` for short channel-isolation checks or `SNAPPERDROP_VIRTUAL_AUDIO=sync` for the ten-minute test. Both use an isolated server with only two null sinks. Long mode runs four independent sessions with a 1.25-second pause in the middle. The [sync verifier](../scripts/verify-recording-sync.mjs) compares flashes to impulses at the beginning, before and after resuming, and near the end. It checks for unexpected channels and a maximum absolute offset of 100 ms. Never point the lab tests at a personal desktop or audio server.

### Interactive acceptance

Use generated patterns and a disposable folder. Exercise the [acceptance checklist](../specs/019-screen-recording/tasks.md) on each supported desktop. Confirm that ordinary typing, editable controls and password fields never produce badges. Check left, right and double clicks, scope boundaries, pause and resume, loss of focus and permission revocation. Verify the saved movie in a separate player. For a manual browser check open the receiver locally, choose a short reference MP4 (up to 128 MiB) from Captures, then drag the corresponding card into the page. The browser compares bytes by SHA-256 without uploading the sample. Automated checks can supply the expected digest in the URL fragment.

The ignored Windows test `windows_local_audio_smoke` uses real devices only when explicitly enabled. Get consent for each source and time window before using it. Never include user audio, private frames or temporary media in a commit. See the [verification record](../specs/019-screen-recording/results.md) for measured results and remaining checks.

## Release tooling

Build the [Rust release CLI](../tools/release/main.rs) with `cargo build --locked --features release-tools --bin snapper-release`. It handles packaging on all three operating systems. Windows uses the SDK’s MakeAppx for MSIX and SignTool for optional publisher signing. Run `cargo test --locked --features release-tools --bin snapper-release` for packaging tests. See [release instructions](RELEASE.md) for candidates, signing and verification.

## macOS and Linux development

Use a current stable Rust toolchain, the system linker and a graphical session. Run `cargo build --locked`, `cargo test --locked --all-features`, then `cargo run --locked -- --recent` or `cargo run --locked -- --capture` on the target. Debug builds also accept `--fixtures=3` to try dragging synthetic images.

- On macOS, install Xcode Command Line Tools. Allow screen recording when testing the system picker. Check refusal, retry, Retina scaling and Finder drops using the [Mac checklist](../specs/014-macos-native/results.md).
- The Linux preview requires glibc 2.35 or newer. On Linux, provide a working graphics driver, fonts for both languages and a session bus. X11 selection uses Shape and RandR. Wayland capture needs a Screenshot portal v3 or newer advertising the requested mode. System shortcut support depends on GlobalShortcuts. Install `wl-clipboard` for Wayland image copy. A status menu needs a StatusNotifierItem host.
- The optional [Linux desktop entry](../packaging/linux/io.github.yono92.SnapperDrop.desktop) expects `snapperdrop` on the desktop's PATH. Use the matching icon name `io.github.yono92.SnapperDrop.png` with [this icon](../icons/128x128.png). No launcher is installed by the build.

### Linux isolated integration tests

Use a disposable Xvfb display with private Xauthority, XTEST, a test-only HOME, TMPDIR and XDG runtime/config directories. These tests inject input and replace clipboard contents. Never point them at a personal desktop. Run the following commands in separate sessions.

```sh
# Shell connected exclusively to the private Xvfb, with DISPLAY and XAUTHORITY set
unset WAYLAND_DISPLAY WAYLAND_SOCKET
XDG_SESSION_TYPE=x11 SNAPPERDROP_XVFB=isolated cargo test --locked --all-features -- --include-ignored --test-threads=1 --skip isolated_wayland
```

```sh
# Shell connected exclusively to a private Weston socket with a pointer seat
# Set WAYLAND_DISPLAY to that socket and ensure the test bus has no portal services.
unset DISPLAY
XDG_SESSION_TYPE=wayland SNAPPERDROP_WAYLAND=isolated dbus-run-session -- cargo test --locked --all-features isolated_wayland -- --ignored --test-threads=1
```

[Linux results](../specs/015-linux-native/results.md) distinguish the Cargo tests from separate receiver and mock portal experiments.

### Cross-target checks

Install the corresponding Rust targets first. These commands check application and test code without linking or running it.

```sh
cargo check --locked --all-features --tests --target aarch64-apple-darwin
cargo check --locked --all-features --tests --target x86_64-apple-darwin
cargo check --locked --all-features --tests --target x86_64-unknown-linux-gnu
```

## 한국어 개발 안내

`main`은 [Rust](../Cargo.toml)와 [Iced](../src/iced_ui/)를 사용하는 단일 Cargo 패키지입니다. 배포 대상은 Windows 11 x64와 Linux x64 실험판입니다. macOS와 Linux 개발 빌드는 위의 [운영체제별 안내](#macos-and-linux-development)를 참고하세요. 앱을 빌드하는 데 Node.js나 웹 프런트엔드 도구는 필요하지 않습니다.

## Windows 빌드와 실행

Rust 1.94 이상과 Windows용 링커를 준비하세요. EXE 아이콘과 버전 정보를 넣기 위해 GNU는 `windres`, MSVC는 Windows SDK의 `rc.exe`가 PATH에 있어야 합니다. GNU 도구 모음으로 검증한 환경은 [검증 기록](../specs/011-iced-only/results.md)에 적었습니다. 첫 빌드에는 의존성을 받기 위한 인터넷 연결이 필요합니다. 프로젝트 루트에서 실행하세요.

```powershell
cargo run --locked
cargo build --release --locked
```

배포용 빌드의 실행 파일은 `target/release/snapperdrop.exe`입니다. 실행 중인 앱이 있으면 새 프로세스는 기존 앱에 요청을 전달합니다. 다른 빌드를 시험하기 전에 필요한 사진을 저장하고 트레이에서 종료하세요.

| 인자 | 동작 |
| --- | --- |
| `--recent` | 최근 캡처 카드를 열기. 인자가 없을 때도 같습니다. |
| `--capture` | 사용자가 촬영 대상을 선택할 수 있도록 캡처 도구 열기 |
| `--fixtures=3` | 디버그 빌드에서만 합성 PNG 1~5장으로 드래그 시험 |

## 테스트

미리보기 9의 합성 미디어, 배율별 화면, Linux 패키지 검사 명령은 [위의 실행 절차](#preview-9-verification)를 참고하세요. 장치 입력은 별도로 동의를 받은 경우만 시험합니다. 실제 사용자의 화면이나 소리가 있을 수 있는 환경에서는 무시된 시험 전체를 일괄 실행하지 마세요.

```powershell
cargo test --locked
cargo run --locked -- --fixtures=3
cargo test --locked --features card-preview --lib preview_ -- --ignored --test-threads=1
```

마지막 명령은 GPU와 Windows 글꼴을 사용해 합성 카드와 메뉴를 `artifacts/`에 그립니다. 실제 드래그 수신과 촬영은 별도로 검증합니다. [영역·창·화면 시험](../specs/008-capture-modes/quickstart.md) · [카드 시험](../specs/009-capture-card/results.md) · [트레이 시험](../specs/010-tray-menu/results.md)

## 코드 위치

| 경로 | 역할 |
| --- | --- |
| [src/iced_ui](../src/iced_ui/) | 카드, 트레이 메뉴, 편집기와 작업 처리 |
| [src/platform](../src/platform/) | 모니터, 선택기, 단축키, 트레이 아이콘과 파일 드래그 |
| [src/app](../src/app/) | 작업 목록과 파일 전달 수명 |
| [src/domain](../src/domain/) | 캡처, 편집, 드래그와 만료 규칙 |
| [src/storage](../src/storage/) | PNG, 축소본과 임시 파일 정리 |
| [tests/fixtures](../tests/fixtures/) | 디버그와 테스트용 합성 PNG |

[언어 문구](../src/i18n.rs) · [설정과 단축키 규칙](../src/preferences.rs) · [공통 원칙](PRINCIPLES.md) · [제품 기획](PRD.md) · [기술 설계](ARCHITECTURE.md) · [개인정보](PRIVACY.md) · [배포 절차](RELEASE.md)

## 이전 구현

기존 Tauri 앱, 웹 프런트엔드, 설치 및 업데이트 도구, 웹 수신 시험 페이지는 [legacy/tauri](https://github.com/yono92/snapperdrop/tree/legacy/tauri)에 보관했습니다. 001~010 문서 중 이전 경로와 명령은 해당 시점의 기록입니다. 현재 구조로 바뀐 범위와 이전 버전 실행 방법은 [011 전환 기록](../specs/011-iced-only/plan.md)에 있습니다.
