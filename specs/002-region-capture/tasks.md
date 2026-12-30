# 002 · 영역 촬영 작업

## 1. 준비
- [X] T001 `src-tauri/Cargo.toml`과 `src-tauri/capabilities/selection.json`에서 촬영 의존성과 선택 창 권한을 제한한다.

## 2. 기반
- [X] T002 `src-tauri/src/domain/region.rs`에 data-model.md의 Region.rect 계산 및 혼합 배율 경계 시험을 추가한다.

## 3. US1 · 한 화면 영역 촬영 (P1)
눈금 사각형만 원본 PNG에 나타나야 한다.
- [X] T003 [P] [US1] `src/lib/selection/Overlay.svelte`에서 영역과 취소 입력을 요청별로 보낸다. FR-001
- [X] T004 [P] [US1] `src-tauri/src/platform/capture.rs`에서 data-model.md의 SelectionSession.monitor를 검증하고 숨김 이후 영역 촬영을 수행한다. FR-001·002
- [X] T005 [US1] `src-tauri/src/app/capture.rs`와 `src-tauri/src/commands.rs`에서 data-model.md의 SelectionSession.requestId와 창 신원을 검사하고 단일 완료를 적용한다. FR-001·002

## 4. US2 · 추가 촬영 복구 (P2)
추가·취소를 번갈아 실행했을 때 성공한 사진만 남긴다.
- [X] T006 [US2] `src-tauri/src/domain/mod.rs`와 `src-tauri/src/storage/mod.rs`에서 data-model.md의 SelectionSession.mode에 따른 커밋·복원을 구현한다. FR-003·004
- [X] T007 [US2] `src/App.svelte`와 `src/lib/ipc/index.ts`에 촬영과 추가 요청, 오류 후 다시 시도 동작을 연결한다. FR-003·004

## 5. US3 · 권한과 지원 환경 (P3)
권한을 거부하거나 영역 선택이 불가능하면 새 사진이 없어야 한다.
- [X] T008 [US3] `src-tauri/src/platform/portal.rs`와 `src-tauri/src/platform/capture.rs`에서 권한과 영역 지원을 확인하고 원본을 보호한다. FR-005

## 6. 통합 검증
- [ ] T009 자동 시험 및 SC-001·002·003 실측을 `specs/002-region-capture/results.md`에 환경별로 기록한다.

T001 → T002 → T003·T004 → T005의 한 장을 우선한다. US2의 추가와 US3의 포털은 개별 시험할 수 있다. 카드와 OS 어댑터의 파일이 겹치지 않는 작업만 병행한다.
