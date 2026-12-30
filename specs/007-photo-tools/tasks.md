# 007 · 사진 편집과 합치기 작업

[명세](spec.md) · [계획](plan.md) · [자료 제약](data-model.md) · [계약](contracts/ipc.md) · [검증 절차](quickstart.md)

## 1. 준비

- [X] T001 `src/lib/ipc/index.ts`와 `src-tauri/src/domain/composition.rs`에 계약의 `Draft`, `Mark`와 결과 유형을 선언한다. FR-001·002·004
- [X] T002 `scripts/verify-project.mjs`에서 두 명령을 카드 전용으로 검사하도록 정의한다. FR-001·007

## 2. 공통 기반

- [X] T003 [P] `src/lib/editor/geometry.test.ts`에서 좌표, 크기, 입력 중단, 합치기를 시험한다. SC-001·002·003·006
- [X] T004 [P] `src-tauri/src/domain/composition/tests.rs`와 `src-tauri/src/storage/composition/tests.rs`에 경계·화살표·가림·순서·크기 시험을 작성한다. SC-001·003·006
- [X] T005 `src-tauri/src/domain/mod.rs`와 `src-tauri/src/domain/composition.rs`에 `Plan` 검증, 작업 예약, 결과 전환과 세대별 보관을 구현한다. FR-001·004·006·007·008

## 3. US1 · 표시와 가리기

- [X] T006 [P] [US1] `src-tauri/src/storage/composition.rs`와 `src-tauri/src/storage/mod.rs`에 읽기 제한, 화살표와 불투명 가림, 결과 PNG 생성을 구현한다. FR-002·007
- [X] T007 [P] [US1] `src/lib/editor/geometry.ts`, `src/lib/editor/Editor.svelte`에서 대상 선택, 좌표·미리보기, 취소와 키보드 조작을 구현한다. FR-001·002·003·008
- [X] T008 [US1] `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/card.json`에 제작과 복귀 계약을 연결한다. FR-001·005·006
- [X] T009 [US1] `src/App.svelte`, `src/lib/state/session.ts`와 `src/lib/Icon.svelte`에 편집 진입과 결과 전환을 연결한다. FR-003·005·008

## 4. US2 · 합치기

- [X] T010 [P] [US2] `src-tauri/src/storage/composition.rs`에서 각 입력의 위치와 크기를 검사하고 결과를 조립한다. FR-004·008
- [X] T011 [P] [US2] `src/lib/editor/Editor.svelte`와 `src/lib/editor/geometry.ts`에서 방향 선택, 원본 크기·순서와 처리 한계를 표시한다. FR-003·004·008
- [X] T012 [US2] `tests/ui/harness.ts`와 `tests/ui/composition-mock.ts`에서 합성 시료로 결과를 실제로 그리고 형식을 검사한다. SC-001·003

## 5. US3 · 공유와 원본 복귀

- [X] T013 [P] [US3] `src-tauri/src/domain/tests.rs`에 복귀·유예·설치 예약·중복·만료·잘못된 요청 시험을 작성한다. SC-004·005·006
- [X] T014 [P] [US3] `src/App.svelte`, `src/lib/card/CaptureCard.svelte`, `src/lib/recent/Recent.svelte`에 결과 식별과 원본 노출 확인을 연결한다. FR-005·006·007
- [X] T015 [US3] `tests/ui/dom.mjs`와 `tests/ui/browser.mjs`에 결과 하나만 전달, 원본 복귀와 실패 후 재시도 시험을 추가한다. SC-002·004·006

## 6. 통합

- [X] T016 `README.md`, `docs/PRD.md`, `docs/ARCHITECTURE.md`, `docs/PRIVACY.md`와 `specs/007-photo-tools/results.md`에 기능 경계와 자동 검증 결과를 기록한다. FR-001~008
- [ ] T017 `specs/007-photo-tools/quickstart.md`의 Rust 및 브라우저 검사를 실행해 `specs/007-photo-tools/results.md`에 남긴다. SC-001~006
- [ ] T018 `specs/007-photo-tools/results.md`에 합성 패턴 설치본의 원본·결과 수신과 지연 읽기를 환경별로 기록한다. SC-004·005

## 의존성과 구현 전략

T001 → T002 → T003·T004 → T005 순으로 공통 검사를 정의한다. 이후 US1의 한 장 편집부터 검증하고 같은 모델에 US2를 추가한다. US3에서 두 경로의 원본 복귀를 대조한 뒤 통합한다. 독립 시험은 US1 한 장 표시, US2 표시 없는 합치기, US3 드롭한 결과를 보존하며 복귀하는 장면이다. 병행 가능한 예는 US1 T006·T007, US2 T010·T011, US3 T013·T014다. 실측은 소스 작성과 별개로 표시한다.
