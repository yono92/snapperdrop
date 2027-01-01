# SnapperDrop Preview 8 · Record, trim and drag

**Draft for a GitHub prerelease** · `v0.1.0-preview.8`

Record a region, a window or a display. Pause when you need to, then stop and drag the saved MP4 into a folder or attachment field. Use **From** and **To** to save a shorter copy or export a silent GIF. The original recording stays in Captures.

- Choose a target of 15, 30 or 60 FPS and one of three quality levels. The default is silent video at 30 FPS.
- Assign shortcuts for recording and pausing in Settings. Both start unassigned.
- Highlight the cursor, clicks and supported shortcuts on compatible desktops. These effects are off by default. Text visible on screen can still appear in the video.
- Optionally share a selected clip or up to five frames through local MCP after reviewing the request. Audio requires a separate choice. The receiving client can send data to an external service.

**Before recording**, install a trusted [FFmpeg](https://ffmpeg.org/download.html) build with libx264, PNG and GIF support. The archives do not include it. Make FFmpeg available on PATH or set `SNAPPERDROP_FFMPEG` to its absolute path. Restart SnapperDrop. On macOS the app also checks the standard Intel and Apple Silicon Homebrew paths.

| Platform | What to expect |
| --- | --- |
| Windows 11 x64 | Optional microphone and system sound. The portable executable is unsigned. |
| macOS 13+ on Apple Silicon or Intel | Select the archive for your processor. Screen recording requires permission. Microphone support depends on FFmpeg with AVFoundation. System sound is unavailable. These test builds are ad hoc signed and lack notarization. |
| Linux x64, X11 | Shortcuts require one selected window, AT-SPI and a supported focused control. Window recording needs a compositor. |
| Linux x64, Wayland | Confirm a window or monitor in the desktop portal. For a cropped area the app receives the entire chosen monitor and crops before encoding. Requires PipeWire and GStreamer. Only the system cursor is available where supported. |

Save work and quit the running version from the tray before switching builds. Keep the extracted files together. To go back, quit the test build and reopen the previous version. Clear history does not delete saved videos.

[Recording guide](https://github.com/yono92/snapperdrop/blob/test/019-video-desktops/docs/RECORDING.md) · [Test evidence and open checks](https://github.com/yono92/snapperdrop/blob/test/019-video-desktops/specs/019-screen-recording/results.md)

## 한국어

영역, 창 또는 모니터를 선택해 녹화하세요. 잠시 멈췄다 이어서 녹화하고 **정지 및 저장**을 누르면 영상 카드에서 MP4를 폴더나 첨부 칸으로 끌어다 놓을 수 있습니다. **시작**과 **끝**을 지정해 짧은 MP4나 무음 GIF를 만들어도 원본은 Captures에 남습니다.

- 기본값은 30 FPS, 표준 화질, 무음입니다. 15·30·60 FPS와 화질 3단계를 고를 수 있습니다. 녹화와 일시정지 단축키는 설정에서 직접 지정하세요.
- 클릭·커서·단축키 효과는 처음에 꺼져 있습니다. 화면에 보이는 개인정보는 영상에 그대로 남을 수 있습니다.
- 로컬 MCP를 켜면 요청을 확인한 뒤 선택 구간 또는 최대 5장의 프레임을 한 번 공유할 수 있습니다. 소리는 별도로 선택합니다. 수신 앱이 외부 서비스에 전송할 수 있습니다.

**녹화에는 libx264·PNG·GIF를 지원하는 FFmpeg가 별도로 필요합니다.** PATH에 추가하거나 `SNAPPERDROP_FFMPEG`에 실행 파일의 절대 경로를 지정하고 앱을 다시 시작하세요.

Windows 11 x64 ZIP은 서명되지 않았습니다. Mac은 CPU별 시험판이며 공증을 받지 않았고 시스템 소리는 지원하지 않습니다. X11 단축키 표시는 선택한 창에서 AT-SPI로 확인된 비편집 컨트롤에만 적용됩니다. Wayland에서는 포털로 공유한 모니터에서 네 가장자리를 잘라 저장합니다. 클릭·단축키 효과는 지원하지 않습니다.

기존 앱은 트레이에서 종료한 뒤 바꾸세요. 이전 버전으로 돌아갈 때도 같은 방법으로 종료하세요. 기록을 비워도 저장한 영상은 유지됩니다.

[녹화 사용법](https://github.com/yono92/snapperdrop/blob/test/019-video-desktops/docs/RECORDING.md#한국어) · [운영체제별 시험 결과](https://github.com/yono92/snapperdrop/blob/test/019-video-desktops/specs/019-screen-recording/results.md)
