# 006 · Iced 전환의 근거와 위험

2026-12-30 · [계획](plan.md) · [판정표](results.md)

## 1. 상주 비용을 줄이려면 어디를 바꿔야 하는가

**선택** 현행 Tauri판 A, 창을 필요할 때만 만드는 Tauri판 B, Rust + Iced 0.14.0 후보 C를 비교한다. A와 B가 C의 대안이다. B만으로 같은 효과가 나면 B를 우선 검토한다.

[현행 카드 생성](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/window.rs)은 촬영으로 시작해도 숨긴 창을 만들고, [카드 닫기](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/app/desktop.rs)는 창을 숨길 수 있다. [영역 선택](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/app/capture.rs)은 모니터별 웹뷰를 만들고 파괴한다. [유지 관리](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/app/mod.rs)에도 주기적인 깨우기가 있다. UI 교체만으로 이 작업이나 PNG 인코딩 비용이 사라지지는 않는다.

[Iced daemon](https://docs.rs/iced/0.14.0/iced/fn.daemon.html)은 열린 창이 없어도 실행된다. [0.14.0 구현](https://github.com/iced-rs/iced/blob/0.14.0/winit/src/lib.rs#L1284-L1305)은 마지막 창을 닫으면 compositor 참조를 놓는다. 창 숨김에는 이 근거를 적용할 수 없다. 운영체제의 자원 회수량과 재초기화 비용은 측정 대상이다. [렌더러 선택](https://github.com/iced-rs/iced/blob/0.14.0/Cargo.toml)은 첫 비교에 wgpu를 사용하고 소프트웨어 렌더러는 별도 실험으로 분리한다.

[WebView2 프로세스 모델](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/process-model)에 따라 앱 프로세스 하나만 측정하면 A와 B의 비용을 빠뜨릴 수 있다. [Windows 메모리 계수](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex2)의 전용 작업 집합과 별도 커밋량을 구분한다. [Tauri 설치 문서](https://v2.tauri.app/distribute/windows-installer/#webview2-installation-options)의 오프라인 설치 추가분 약 127MB는 다운로드 크기 추정치다. 상주 메모리와 별도로 기록한다.

## 2. 가장 먼저 검증할 기능은 외부 파일 드래그다

**선택** 실제 Iced 카드에서 준비된 파일을 끌어 본다. 독립적인 다른 도구의 예제와 창 안에서만 움직이는 데모는 송신 검증에 쓸 수 없다.

- **Windows·macOS**. [Iced의 창 접근](https://github.com/iced-rs/iced/blob/0.14.0/runtime/src/window.rs#L426-L444)과 [창 핸들](https://github.com/iced-rs/iced/blob/0.14.0/runtime/src/window.rs#L180-L183)을 통해 [drag의 입력 형식](https://docs.rs/drag/latest/drag/)을 연결할 후보가 있다. 사용 중인 raw-window-handle 버전, 실제 마우스 이벤트의 유효 시간, 메인 스레드 및 동기·비동기 완료를 실측한다. 예약된 작업을 실행할 때 원래 입력이 끝났다면 전송을 거부한다.
- **X11**. [기존 어댑터](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/drag.rs)는 GTK 창을 받는다. 기본 Iced 창에는 같은 계약이 없어 [Xdnd](https://www.freedesktop.org/specifications/xdnd/) 송신을 별도 검증한다. 원래 창과 입력에서 시작하고 XdndSelection 소유, 대상 응답, 데이터 요청 및 Finished까지 처리한다. 클립보드 선택을 쓰지 않는다.
- **Wayland**. [시스템 프로토콜](https://wayland.freedesktop.org/docs/html/apa.html#protocol-spec-wl_data_device)은 원래 표면과 입력 일련번호를 요구한다. [Iced 마우스 이벤트](https://docs.rs/iced/latest/iced/mouse/enum.Event.html)의 ButtonPressed만으로는 얻지 못한다. 원래 연결과 좌석에서 버튼을 누를 때부터 입력을 보존하는 통합 지점을 먼저 검증한다. 다른 창을 뒤늦게 열어 동작을 넘기는 방안은 제외한다. 포털의 영역 촬영 성공은 파일 송신의 증거가 될 수 없다.

**보류 조건** 드래그를 위해 두 번째 클릭, 클립보드 변경, 숨은 웹뷰, XWayland 강제 또는 별도 상주 프로세스가 필요하면 해당 방식은 기각한다. 유지보수할 수 있는 입력 연동이 없으면 Linux를 제외하지 않고 전체 전환을 보류한다. 실제 판정은 [송신 계약](contracts/desktop.md)을 따른다.

## 3. 한 앱에서 두 구현을 비교하는 방식

**선택** 저장소 안의 기존 Cargo 패키지 하나로 세 실행 파일을 따로 빌드한다. 배포용 기본값은 Tauri다. 비교용 Iced 바이너리에 Tauri 런타임이 섞이지 않도록 의존성 트리와 실행 프로세스를 확인한다. 두 프레임워크의 이벤트 루프를 한 프로세스에서 동시에 시작하는 구성은 배제한다.

[tray-icon](https://docs.rs/tray-icon/latest/tray_icon/)과 [global-hotkey](https://docs.rs/global-hotkey/latest/global_hotkey/)는 이벤트 루프와 스레드 제약이 있다. OS 이벤트를 앱에 전달하고 Iced 구독으로 깨우는 경로를 검증한다. Wayland에서는 004의 포털·실행기 경로를 유지한다. 중복 실행은 사용자별 단일 소유자와 로컬 전달, 복사는 명시적 이미지 쓰기로 한정한다. 비교 기간에는 기존 Node 기반 시험·배포 도구를 유지한다.

## 4. 005를 어떻게 이어갈 것인가

**선택** [버전 판정](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/domain/update.rs)과 [저장](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/storage/update.rs)을 우선 재사용한다. [앱 조정](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/app/update.rs)과 [다운로드·설치](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/platform/update.rs)는 Tauri 상태, 메뉴, 실행기, 플러그인에 연결되어 있어 분리한다. 코드 존재와 [기존 시험 완료](../005-auto-update/results.md)는 구별한다.

**대안** [기존 업데이터](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs)는 Tauri 앱 핸들에 의존한다. C에서는 앱 안에 Tauri를 추가하는 대신 기존 전송 제한과 검증 코드를 분리하고 Windows 설치 호출을 별도 어댑터로 둔다. 빌드 전용 서명 도구는 유지할 수 있다. [Tauri 서명 명령](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-cli/src/signer/sign.rs#L98-L111)의 버전 지정 지원을 고정한 CLI에서 확인한다. [NSIS 템플릿](https://github.com/tauri-apps/tauri/blob/dev/crates/tauri-bundler/src/bundle/windows/nsis/installer.nsi)의 업그레이드 인자와 사용자별 설치를 직접 시험한다. 상류 개발 브랜치는 참고 자료이며 실제 호환성은 잠금 버전과 시험 서명으로 판정한다.

[Windows 신뢰 검사](https://learn.microsoft.com/en-us/windows/win32/api/wintrust/nf-wintrust-winverifytrust)와 [업데이트 서명 검증](https://github.com/tauri-apps/plugins-workspace/blob/v2/plugins/updater/src/updater.rs#L1763-L1825)을 각각 유지한다. 두 설치본 간 계약을 보존할 수 없으면 기존판을 유지한다. 세부 절차는 [이전 계약](contracts/upgrade.md)을 따른다.
