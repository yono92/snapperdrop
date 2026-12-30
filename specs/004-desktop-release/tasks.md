# 004 · 데스크톱 실행과 배포 작업

## 1. 준비
- [X] T001 `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/capabilities/card.json`에서 Rust 전용 플러그인과 카드 명령 범위를 확인한다.

## 2. 기반
- [X] T002 `src-tauri/src/domain/launch.rs`에서 data-model.md의 Launch.action, Launch.ready를 구현하고 허용 인자·중복 분기 시험을 추가한다. FR-001

## 3. US1 · 한 인스턴스와 재호출 (P1)
동일한 묶음이 남아 있는 상태에서 재호출과 종료를 구분한다.
- [X] T003 [US1] `src-tauri/src/lib.rs`, `src-tauri/src/app/desktop.rs`에서 최초 실행과 재실행, 닫기와 종료를 조정한다. FR-001·002
- [X] T004 [US1] `src-tauri/src/commands.rs`, `src/App.svelte`에 닫기와 명시적 종료, 사용자 복귀 경로를 제공한다. FR-002

## 4. US2 · 메뉴, 전역 키, 실행기 (P2)
키 충돌과 트레이 부재를 각각 재현해 대체 경로를 확인한다.
- [X] T005 [P] [US2] `src-tauri/src/platform/desktop.rs`에서 data-model.md의 Desktop.tray, Desktop.capture, Desktop.recent에 해당하는 메뉴와 개별 키 등록을 구현한다. FR-003
- [X] T006 [P] [US2] `src-tauri/src/platform/shortcuts.rs`와 `src-tauri/linux/SnapperDrop.desktop`에서 data-model.md의 Desktop.wayland를 기준으로 포털 세션과 실행기 동작을 연결한다. FR-004
- [X] T007 [P] [US2] `src/lib/desktop/`과 `src/lib/ipc/index.ts`에서 키 표시와 등록 문제·대체 경로를 제공하고 Vitest로 시험한다. FR-003·004

## 5. US3 · 설치 후보와 출시 근거 (P3)
설치 파일 하나와 버전·해시·서명 상태를 확인하고 설치부터 제거까지 시험한다.
- [X] T008 [P] [US3] `src-tauri/tauri.conf.json`과 플랫폼 설정, `src-tauri/icons/`에 설치 대상과 앱 아이콘을 지정한다. FR-005
- [X] T009 [P] [US3] `scripts/doctor.mjs`, `scripts/release-windows.mjs`에서 data-model.md의 Release.version, Release.sha256, Release.signature와 잠금 파일, 자동 검사를 확인하는 절차를 만든다. FR-005·006
- [X] T010 [US3] `docs/RELEASE.md`, `README.md`에 서명·배포·보관·제거와 환경별 시험 기준을 기록한다. FR-005·006

## 6. 통합 검증
- [ ] T011 Windows 잠금 빌드와 설치·실행·제거, SC-001~003의 환경별 결과를 `specs/004-desktop-release/results.md`에 남긴다. FR-001~006

T001 → T002 → US1 → US2 → US3 → T011 순으로 진행한다. 독립 파일의 T005~007과 T008~009는 각각 분리해 검토할 수 있다. 먼저 한 인스턴스에서 두 동작을 검증한 다음 패키지를 확인한다.
