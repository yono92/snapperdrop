# 008 · 창·모니터 선택과 영역 유지

[결과](results.md) · [명세](spec.md) · [계획](plan.md) · [입력 계약](contracts/selection.md) · [시험 절차](quickstart.md)

## 1. 준비

- [X] T001 [공통 원칙](../../docs/PRINCIPLES.md), `specs/008-capture-modes/spec.md`와 `plan.md`에 명시적 선택과 출시 전제, 기존판 복귀 방법을 기록한다.

## 2. 공통 기반

- [X] T002 `src-tauri/Cargo.toml`에서 Windows 캡처 API와 GDI의 기능 구성을 확인하고 두 호스트를 분리한다.
- [X] T003 `src-tauri/src/platform/native/selection/picker.rs`에서 [data-model.md](data-model.md)의 `Picker.mode`·`Picker.toolbar`·`Picker.press` 상태와 취소·입력 중복 시험을 작성한다.

## 3. US1 · 영역 (P1)

기존 드래그와 모드 선택 입력을 분리한다. SC-001로 확인한다.

- [X] T004 [P] [US1] `src-tauri/src/platform/native/selection/paint.rs`에서 배율별 도구 모음과 모드 안내·상태 표시를 만든다.
- [X] T005 [US1] `src-tauri/src/platform/native/selection.rs`에서 선택 창 입력, 단축키, 드래그와 해제 수명을 연결한다.

## 4. US2 · 창 (P1)

겹친 두 창 시험 SC-002와 대상 변경 시험 SC-005로 확인한다.

- [X] T006 [P] [US2] `src-tauri/src/platform/native/selection/window.rs`에서 [data-model.md](data-model.md)의 `Target.window` 식별·제외·변경 검사를 구현한다.
- [X] T007 [US2] `src-tauri/src/platform/native/selection/frame.rs`와 `selection.rs`에서 선택한 창 한 프레임만 읽고 오류와 자원을 정리한다.

## 5. US3 · 화면 전체 (P1)

선택한 화면 한 대의 범위를 SC-003으로 확인한다.

- [X] T008 [US3] `src-tauri/src/platform/native/selection/picker.rs`와 `selection.rs`에서 [data-model.md](data-model.md)의 `Target.screen` 검증, 강조와 단일 화면 확정을 연결한다.

## 6. US4 · 추가 촬영 (P1)

서로 다른 모드에서 한 장씩 추가하고 취소 시 보존하는 동작을 SC-004·005로 확인한다.

- [X] T009 [P] [US4] `src-tauri/src/iced_ui/work.rs`와 `tests.rs`에서 선택 실패 안내와 추가 촬영 실패 시 묶음·버전 보존을 검증한다.

## 7. 통합과 출시 판단

- [X] T010 `README.md`, `docs/PRD.md`, `docs/ARCHITECTURE.md`, `docs/RELEASE.md`에 진입점과 공개 조건을 반영한다.
- [X] T011 두 호스트 시험, Windows 시험 빌드와 릴리즈 설정 검사를 실행하고 `specs/008-capture-modes/results.md`에 기록한다.
- [ ] T012 `specs/008-capture-modes/results.md`에 SC-001~003·005의 실기기 결과를 기록한다. 다중 모니터와 창 겹침을 포함한다.
- [ ] T013 `specs/008-capture-modes/results.md`에 SC-004 외부 수신과 실제 설치 후보의 회귀 결과를 기록한 뒤 006의 출시 조건과 대조한다.

## 의존성과 실행 순서

T001 → T002 → T003 후 US1의 영역 회귀를 먼저 확인한다. US1의 표시와 US2의 창 식별을 나눠 진행할 수 있다. US3의 모니터 좌표와 US4의 카드 보존 시험도 독립적이다. 모드별 구현 후 T010~T011을 실행한다. T012와 T013은 독립적으로 기록하며 자동 시험만으로 완료 처리하지 않는다.
