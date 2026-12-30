# 003 · 카드와 최근 작업

## 1. 준비
- [X] T001 `src-tauri/Cargo.toml`과 `src-tauri/build.rs`에 명시적 클립보드 쓰기 및 카드 명령을 설정한다.

## 2. 기반
- [X] T002 `src-tauri/src/domain/mod.rs`에 data-model.md의 History.jobs, History.activeJobId, Job.expiresAt, Job.revision 검증을 구현한다. FR-002·005

## 3. US1 · 최신 작업 재호출 (P1)
새 카드는 접히고 다시 열면 최신 작업 하나만 펼쳐진다.
- [X] T003 [P] [US1] `src/lib/state/fold.ts`에서 data-model.md의 Card.fold를 구현하고 시간 경계를 시험한다. FR-001
- [X] T004 [P] [US1] `src/lib/recent/Recent.svelte`와 `src/App.svelte`에서 작업 전환과 닫기를 연결한다. FR-002

## 4. US2 · 한 장 편집과 복사 (P2)
세 장에서 중간 사진을 복사·제거해 남은 순서를 확인한다.
- [X] T005 [P] [US2] `src-tauri/src/commands.rs`와 `src-tauri/src/storage/mod.rs`에서 변경된 묶음의 파일을 준비하고 원본 복사 동작을 제공한다. FR-003·004
- [X] T006 [P] [US2] `src/lib/card/CaptureCard.svelte`에 사진별 복사·제거와 묶음 손잡이를 배치한다. FR-003·004

## 5. US3 · 만료와 보관 (P3)
기록이 사라져도 기존 파일은 마지막 유예까지 유지된다.
- [X] T007 [US3] `src-tauri/src/app/mod.rs`에서 만료·삭제·종료 시 전달 사본을 독립적으로 정리한다. FR-002·005

## 6. 통합 검증
- [ ] T008 SC-001·002·003의 자동 및 실측 결과를 `specs/003-card-history/results.md`에 기록한다.

T001 → T002 → US1 재호출 → US2 편집 → US3 정리 순이다. 각 이야기에서 상태와 UI가 분리된 작업만 병행한다.

## Phase 7: Convergence

- [X] T009 `src/lib/card/CaptureCard.svelte`와 `src/App.svelte`에서 마지막 사진 빼기를 확인 후 처리하고 `tests/ui/dom.mjs`에서 취소와 빈 작업 제거를 검증한다. per US2/AC1 (partial)
