# Screen recording · Preview 9 candidates

[한국어](#한국어) · [Requirements](../specs/019-screen-recording/spec.en.md) · [Preview 9 verification](../specs/020-production-readiness/results.md) · [Preview 8 verification](../specs/019-screen-recording/results.md)

This feature is in the development tree. The published Preview 7 and the earlier Store submission do not contain the MP4 recorder. Existing five-second GIF capture remains available on Windows and X11.

## Record a clip

1. Save work in the running version and quit from its tray menu. Start the test executable. The two builds use the same desktop session and preferences.
2. Choose **Record screen** on the empty card, **… → Capture tools → Record screen** from a photo, or use the tray. Pick a frame rate, quality and optional audio sources. The default is silent H.264 video at a target of 30 FPS. On Windows, click the name under an enabled audio source to cycle through devices. System audio can include other apps.
3. Choose a region, a window or one display. Verify the target, then press **Start recording**. A region includes notifications and other windows that appear over it. Escape cancels before recording begins. Use **Pause**, **Resume** or **Stop and save** while recording. On Unix desktops, reopen the app to pause and bring back the controls.
4. Drag the saved poster into a folder or attachment field. **Play** opens the default player. Scrub with **Seek**, select **From** and **To**, then save a new MP4 or WebM, or export a silent GIF up to 30 seconds within 1280 × 720. **Original** returns to the recording. **Recent video** reopens the last video card during this session.
5. Assign **Record / Stop** and **Pause / Resume** in Settings. Both are initially unassigned. The first shortcut opens the picker workflow or stops a recording. A region or window still requires local confirmation. Wayland uses desktop-managed shortcuts where available.

## Format and encoder

Choose **MP4** for H.264 or **WebM** for VP9. WebM needs libvpx-vp9 and uses libopus for sound. WebM and trimmed clips use CPU encoding. An MP4 with sound uses AAC. The result card shows the codec that produced the file. Use the original if an attachment field does not accept WebM, or export a new MP4.

**Software** is the MP4 default. **Auto** tries platform encoders with a short, generated clip before opening the picker and uses software if hardware trials fail. **Hardware** requires a successful trial. If the driver rejects the real resolution or stops responding, retry with software and a smaller selection. Switching codecs during a recording is unsupported. A successful trial at 640 × 360 does not guarantee real-time capture at full resolution.

## Local requirements

Use a trusted [FFmpeg](https://ffmpeg.org/download.html) build with libx264, PNG and GIF support. SnapperDrop checks an absolute `SNAPPERDROP_FFMPEG` override, the executable directory and absolute entries on PATH. It runs local subprocesses and does not download an encoder. Standard Preview 9 packages use external FFmpeg. The DEB requires the distribution package. Only the local Windows Media tests include the encoder. See [package details](FFMPEG.md). On macOS the app also checks `/opt/homebrew/bin/ffmpeg` and `/usr/local/bin/ffmpeg`. For Store testing use an absolute path outside the installed package and restart the app after changing the environment.

| Desktop | Development path | Limits and dependencies |
| --- | --- | --- |
| Windows 11 x64 | Region, window and display. WASAPI playback and microphone endpoints. | A working capture device and control-window exclusion are required. Optional pointer and shortcut effects are burned into the video. Shortcut badges need an eligible focused control inside the target. |
| macOS 13+ | Native ScreenCaptureKit adapter and screen recording permission. | Build on a Mac with Xcode tools. FFmpeg AVFoundation handles the microphone. ScreenCaptureKit system audio is opt-in and still needs live-device verification. Window audio may include other windows from that app. Region or display audio can include other apps. Shortcut badges require Accessibility and Input Monitoring access. Check display selection, device permissions and input effects in an interactive Mac session. |
| Linux X11 | Region, window and monitor. Optional cursor and click effects. **Show shortcuts** restricts recording to one selected window. The app uses AT-SPI to verify the focused control and its bounds. If the AT-SPI connection cannot start, turn off **Show shortcuts** to record. Missing or slow control metadata can suppress badges. | Requires XRandR and a composited window for window capture. Audio requires FFmpeg PulseAudio input. |
| Linux Wayland | Confirm a single window or monitor in the desktop portal. For a region, enable **Crop display edges**, adjust the four percentages and choose one monitor. The app receives the whole monitor and crops before encoding. A size change interrupts recording. | Requires ScreenCast, PipeWire and GStreamer with `gst-launch-1.0`, `pipewiresrc`, `videoconvert` and `pngenc`. The system pointer is optional if the portal offers it. Custom cursor, click and shortcut effects are unavailable. Test on each compositor. |

A recording can contain up to nine million input pixels. Use a smaller target or lower FPS on slow systems. The app checks for 64 MiB free at start and during recording. Leave room for temporary data and the final file, especially with audio. Device loss, lock or changing displays can interrupt a recording. An interrupted card represents only the playable portion. Avoid changing displays or locking the session during testing.

## Pointer and shortcut effects

Turn on **Click ripples**, **Highlight cursor** or **Show shortcuts** for one recording. Open **Pointer and keys** to choose a size, gold/mint/pink accent, opacity (50/80/100%), duration (0.5/1.0/1.8 seconds) and bottom-left, center or right position for shortcut badges. These style choices persist. Each input switch starts off. A left click uses the accent, a right click uses orange, and a second press of the same button within 450 ms and six pixels adds a second ring. Brief presses between samples can be missed. X11 samples clicks independently of the video frame rate.

Windows and eligible X11 windows can show Ctrl+C, V, Z, X, Y, A, S and F combinations, Alt+Left/Right, Enter, Esc, Tab and arrows. The Mac adapter uses Command equivalents including Command+Shift+Z for redo. Badges require a supported, focused, non-editing control such as a list item, a tree or a button. The renderer clears the badge when eligibility is lost. It never displays ordinary typing or reads clipboard contents. **This protects only the badge.** Text and secrets visible on the screen can still be recorded. Review the output before sharing. A delayed audio source can leave gaps. Check playback if you see an audio warning.

## Storage and sharing

Saved MP4, WebM and GIF files remain in `Captures` beside the settings file, even with PNG archiving off. On Windows this is normally `%LOCALAPPDATA%\SnapperDrop\Captures`. Use **Open captures folder** to locate the files. Clearing photo history never deletes them. Temporary video, PCM and review data are unencrypted. A crash or an external player holding a file open can leave temporary files. See [Privacy](PRIVACY.md).

For [MCP](MCP.md), enable local requests and **Allow selected video sharing**. Keep the completed MP4 or WebM card open and set a range. Ask the client to call `request_video_review` without arguments. Review a silent set of up to five timestamped PNGs or a re-encoded MP4. Audio requires a separate choice for this clip. Play the clip before sending. Approve once only if you initiated the request. The client may upload the result. Use frames if the client cannot interpret embedded video. Each request expires after 90 seconds and allows 8 MiB before base64.

## 한국어

미리보기 9 일반판은 외부 인코더를 사용합니다. DEB는 FFmpeg를 필수 의존성으로 설치하며, Windows 로컬 Media 시험본에만 인코더가 포함됩니다. [패키지별 안내](FFMPEG.md#한국어)를 확인하세요. libx264를 지원하는 FFmpeg를 설치하고 PATH에 추가하거나 `SNAPPERDROP_FFMPEG`에 절대 경로를 지정한 뒤 앱을 다시 시작하세요. GitHub 미리보기 7과 이전 Store 제출본에는 MP4 기능이 없습니다.

MP4는 H.264와 AAC, WebM은 VP9과 Opus를 사용합니다. WebM에는 libvpx-vp9와 소리를 넣을 때 필요한 libopus가 있어야 합니다. WebM과 구간 저장은 CPU로 처리합니다. 첨부할 곳에서 WebM을 받지 않으면 MP4로 다시 저장하세요.

MP4의 기본값은 **소프트웨어**입니다. **자동**은 캡처 대상을 고르기 전에 640 × 360 합성 영상으로 가속을 시험하고, 실패하면 소프트웨어로 시작합니다. **하드웨어**에서는 지원되는 인코더가 있어야 시작합니다. 결과 카드에서 실제 사용한 코덱을 확인하세요. 큰 화면에서 실패하면 영역을 줄이고 소프트웨어로 다시 시도하세요. 녹화 도중 코덱을 바꿀 수 없습니다.

Mac에서 시스템 소리를 켜면 선택한 앱의 다른 창도 들릴 수 있습니다. 화면이나 영역을 선택하면 다른 앱의 소리도 포함될 수 있습니다. 실기 오디오 검증이 남아 있습니다.

1. 기존 앱에서 필요한 사진을 저장하고 트레이에서 종료하세요. 테스트판과 기존 앱은 설정과 실행 세션을 공유합니다.
2. 빈 카드의 **화면 녹화** 또는 사진 카드의 **… → 캡처 도구 → 화면 녹화**를 누르세요. 기본값은 30 FPS 목표, 표준 화질, 무음입니다. Windows에서 마이크나 시스템 소리를 켜고 장치 이름을 누르면 다음 장치로 바뀝니다. 다른 앱의 소리도 포함될 수 있습니다.
3. **영역 / 창 / 전체 화면** 중 하나를 골라 대상을 확정하고 **녹화 시작**을 누르세요. 영역 안에 뜨는 알림도 녹화됩니다. 선택 중 Esc는 취소입니다. 녹화 중에는 **일시정지 / 재개 / 정지 및 저장**을 사용하세요. macOS와 Linux에서는 앱을 다시 열면 일시정지 후 조작부가 나타납니다.
4. 저장된 영상의 미리보기를 폴더나 첨부 칸에 끌어다 놓으세요. **재생**은 기본 플레이어를 엽니다. **탐색**으로 화면을 확인한 뒤 **시작 / 끝**을 선택해 새 MP4·WebM 또는 최대 30초, 1280 × 720 이내의 무음 GIF를 만들 수 있습니다. **원본 보기**와 **최근 영상**으로 다시 열 수 있습니다.
5. **설정 → 단축키**의 **녹화 선택 / 정지**와 **일시정지 / 재개**는 처음엔 미등록입니다. 첫 단축키는 대기 중에 녹화 화면을 열고 녹화 중에는 저장을 시작합니다.
6. **보관 폴더 열기**에서 결과를 확인하세요. Windows 기본 경로는 `%LOCALAPPDATA%\SnapperDrop\Captures`입니다. PNG 자동 보관을 끄거나 기록을 비워도 영상은 남습니다. 지원 범위와 남은 점검은 [검증 기록](../specs/019-screen-recording/results.md)에 있습니다.

### 포인터와 키 표시

- 녹화할 때 **클릭 파동**, **커서 강조**, **단축키 표시**를 각각 켭니다. 효과는 영상에 남고 다음 녹화에서 다시 꺼집니다. **포인터와 키 표시**를 펼치면 크기, 강조색, 불투명도, 지속 시간, 키 위치를 정할 수 있습니다. 스타일은 다음 실행에도 유지됩니다.
- 왼쪽 클릭은 선택한 강조색, 오른쪽은 주황색입니다. 같은 버튼을 450ms 안에 6픽셀 이내에서 한 번 더 누르면 파동이 두 겹으로 보입니다. 감지 주기보다 짧은 입력은 빠질 수 있습니다. X11에서는 녹화 프레임 속도와 별개로 클릭을 감지합니다.
- Windows에서는 지원되는 목록·트리·버튼 등에 포커스가 있을 때 Ctrl+C·V·Z·X·Y·A·S·F, Alt+좌우, Enter, Esc, Tab, 방향키를 표시합니다. macOS의 Command 조합은 실제 Mac에서 검증이 필요합니다. 일반 문자와 텍스트 입력란은 키 표시에서 제외합니다. **화면에 보이는 민감한 내용은 영상에 그대로 들어갈 수 있습니다.**
- Linux X11에서 단축키 표시를 켜면 창 한 개만 선택할 수 있습니다. AT-SPI로 선택한 창 내부의 비편집 컨트롤과 포커스를 확인할 때만 표시합니다. AT-SPI 연결 단계에서 권한 오류가 나면 **단축키 표시**를 끄고 녹화하세요. 녹화 중 접근성 정보를 확인할 수 없으면 배지가 나오지 않습니다.
- Wayland의 **화면 가장자리 자르기**에서 네 방향의 제거 비율을 고른 다음 **자를 모니터 선택**을 누르세요. 포털에서 공유한 모니터 전체를 앱이 받아 인코딩 전에 잘라냅니다. 도중에 화면 크기가 바뀌면 녹화를 중단합니다. 포털이 허용한 기본 커서만 표시하며 클릭과 키 효과는 지원하지 않습니다.
- 오디오 지연 경고가 뜨면 구간 끝과 재개 직후에 소리가 빠지지 않았는지 확인하세요.

**AI 영상 공유**는 기본 꺼짐입니다. 설정에서 로컬 MCP와 **선택한 영상 공유 허용**을 켜고 완료된 MP4·WebM 카드에서 구간을 정하세요. AI 앱이 `request_video_review`를 호출하면 최대 5장의 프레임이나 MP4를 선택합니다. 소리는 매번 따로 선택합니다. MP4는 재생해서 전체 구간을 확인한 뒤 **이번만 전송**을 누르세요. AI 앱이 외부 서비스로 보낼 수 있습니다. 영상이 지원되지 않는 클라이언트는 프레임을 사용하세요. 요청은 90초에 만료되며 데이터 한도는 8 MiB입니다.
