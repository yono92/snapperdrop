# 002 · 기술 선택

- [xcap Windows 구현](https://github.com/nashaofu/xcap/blob/v0.11.0/src/windows/capture.rs)과 [Tauri 창](https://docs.rs/tauri/2.13.1/tauri/webview/struct.WebviewWindow.html)을 기준으로 모니터별 물리 좌표를 비교한다. 전역 원점은 배치 때만 사용한다. 전체 화면을 찍어 잘라내는 경로는 채택하지 않는다.
- Windows에서는 창 숨김과 가시성 확인 후 [DwmFlush](https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmflush)로 합성 시점을 기다린다. 실제 테두리 혼입 여부를 별도 확인한다.
- [Screenshot 포털](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Screenshot.html)의 영역 대상을 요청할 수 있을 때만 Wayland에서 촬영한다. 대화형 선택만 제공하는 미검증 구성은 미지원으로 처리한다. [ashpd](https://github.com/bilelmoussaoui/ashpd/blob/0.14.3/client/src/lib.rs)의 런타임은 xcap과 같은 async-io로 통일한다.
- 창을 붙잡고 OS 응답을 기다리는 방식을 피한다. 완료 이벤트는 요청 번호별 1회만 처리한다.
- [xcap X11 좌표 처리](https://github.com/nashaofu/xcap/blob/v0.11.0/src/linux/x11/capture.rs)는 모니터별 논리 크기와 실제 픽셀을 기준으로 양 끝을 환산한다. [macOS 영역 좌표](https://github.com/nashaofu/xcap/blob/v0.11.0/src/macos/impl_monitor.rs)도 정수 단위다. 촬영할 수 있는 경계를 화면에서 먼저 표시하고 Rust에서 재검증한다.
- Linux는 명시적인 X11·Wayland 판정을 우선한다. 세션 정보가 없고 Wayland 소켓이 상속되었을 때도 [xcap의 환경 검사](https://github.com/nashaofu/xcap/blob/v0.11.0/src/linux/wayland/mod.rs)를 고려해 영역 전용 포털로 제한한다.
