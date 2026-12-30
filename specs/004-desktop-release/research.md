# 004 · 선택 근거

- [단일 인스턴스](https://v2.tauri.app/plugin/single-instance/) 플러그인을 가장 먼저 등록한다. 두 번째 호출은 실행 파일을 포함한 인자를 전달하므로 첫 항목을 제외하고 허용한 조합만 해석한다. [콜백 형식](https://github.com/tauri-apps/plugins-workspace/blob/single-instance-v2.5.5/plugins/single-instance/src/lib.rs)을 확인했다.
- [전역 키 등록](https://v2.tauri.app/plugin/global-shortcut/)은 동작별로 나눈다. 기본 키는 Ctrl 또는 Command와 Shift를 누른 상태의 F9·F10, 대체 키는 같은 조합의 F7·F8이다. 기본 OS 캡처 키를 피하고, 충돌한 키는 자동으로 교체하지 않는다. [Rust 등록 구현](https://github.com/tauri-apps/plugins-workspace/blob/global-shortcut-v2.4.1/plugins/global-shortcut/src/lib.rs)을 따른다.
- [Wayland 키 포털](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)은 세션별로 등록한다. 시스템이 알려 준 키 조합과 세션 변경을 반영한다. 키 등록에 실패해도 Screenshot 포털은 별도로 시도할 수 있다.
- [트레이](https://v2.tauri.app/learn/system-tray/)에는 두 동작과 종료를 제공한다. Linux에서는 메뉴가 보이지 않을 수 있으므로 [실행기 동작](https://specifications.freedesktop.org/desktop-entry-spec/latest/extra-actions.html)도 제공하고 창을 최소화할 수 있게 한다.
- [Tauri Windows 설치](https://v2.tauri.app/distribute/windows-installer/)는 x64 현재 사용자를 대상으로 NSIS 한 종류부터 검증한다. 잠금 파일이 없으면 설치 과정에서 생성하고 재현 검증에는 잠금 모드를 쓴다. 식별자는 `app.snapperdrop.desktop`, 초기 버전은 0.1.0이다. 서명·공개 전 이름과 게시자는 별도로 확인한다.
