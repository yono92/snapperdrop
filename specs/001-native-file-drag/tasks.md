# 001 · 외부 파일 드래그 작업 목록

[명세](spec.md) · [계획](plan.md) · [모델](data-model.md) · [IPC](contracts/ipc.md) · [검증](quickstart.md)

첫 구현 범위는 **T001~T008**이다. Windows에서 한 장을 전달하는 흐름부터 확인한다. 체크는 해당 작업을 실제로 완료한 경우에만 한다. [P]는 같은 단계에서 서로 다른 파일을 병렬로 작업할 수 있다는 뜻이다.

## 1. 프로젝트 시작

- [ ] T001 루트의 문서·숨김 폴더를 보존하며 Svelte 5·TypeScript·Vite·Tauri 2 뼈대를 추가한다. `package.json`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`과 잠금 파일을 만들고 check, test, tauri 스크립트를 정의한다. 앱 빌드 입력은 번들 안의 UI로 한정한다.
- [X] T002 `src-tauri/build.rs`와 `src-tauri/capabilities/card.json`에 contracts/ipc.md의 카드 명령만 허용한다. `src-tauri/src/lib.rs`에 Rust 상태를 등록하고 외부 경로·다른 창의 접근을 거부한다.

## 2. 공통 기반

- [X] T003 [P] `src-tauri/src/domain/mod.rs`에서 data-model.md의 Job.revision, Job.orderedPhotoIds, DragAttempt.kind, DragAttempt.photoIds 제약을 검증한다. 빈 배열·중복·다른 묶음·오래된 버전·임의 순서·부분 묶음의 거부 시험을 포함한다. FR-06
- [ ] T004 [P] `src-tauri/src/storage/mod.rs`와 `tests/fixtures/`에서 개인정보 없는 합성 시료, 한글·공백 경로, 원본과 썸네일 준비를 구현한다. data-model.md의 Photo.pngRef를 따르고 디스크 오류 시 미완성 파일이 노출되지 않는지 시험한다. FR-01

## 3. US1 · 단일 사진 전달 (P1)

목표는 실행 직후 카드 한 장을 탐색기와 오프라인 첨부 영역에 놓을 수 있게 하는 것이다.

- [X] T005 [P] [US1] `tests/receiver/index.html`에 오프라인 파일 입력을 만들고 개수·픽셀 크기·시료 내용 일치를 표시한다. 외부 요청과 자동 제출을 하지 않는다. FR-01, FR-02
- [X] T006 [US1] `src-tauri/src/commands.rs`와 `src-tauri/src/platform/drag.rs`에 조회·썸네일·숨김·끌기 명령과 네이티브 Files/Copy를 연결한다. data-model.md의 DragAttempt.phase를 따르고 시작 실패 및 종료 콜백을 한 번만 반영한다. 첫 시험 동안 전달 파일을 유지한다. FR-01, FR-06
- [X] T007 [US1] `src/App.svelte`, `src/lib/card/CaptureCard.svelte`, `src/lib/ipc/index.ts`에 작은 카드와 단일 선택 동작을 연결한다. `src/lib/card/card.test.ts`에서 버튼 클릭과 드래그를 구분하고 ID만 한 번 보내는지 mockIPC로 시험한다. FR-01, FR-02
- [ ] T008 [US1] `quickstart.md`의 자동 시험과 Windows SC-01을 실행해 `results.md`에 각각 기록한다. 실기기 미접근 시 해당 검증을 미완료로 남기고 실행 가능한 명령을 안내한다.

## 4. US2 · 재시도와 보관 (P2)

- [ ] T009 [P] [US2] `src-tauri/src/domain/lease.rs`에 data-model.md의 FileLease.keepUntil, FileLease.activeReaders를 구현한다. 가짜 시계로 만료·중복 전달·이전 유예 유지와 활성 파일 보호를 확인한다. FR-04
- [X] T010 [P] [US2] `src/lib/state/drag.ts`와 `src/lib/state/drag.test.ts`에서 취소·거부·실패·늦은 이벤트를 재현하고 카드와 재시도 가능 상태를 복원한다. FR-03
- [ ] T011 [US2] `src-tauri/src/storage/cleanup.rs`와 `src-tauri/src/commands.rs`에 유예, 종료, 재시작 회수, 소유권 검증을 연결한다. `tests/receiver/index.html`의 최초 읽기 시점을 제어하고 SC-02·03 결과를 `results.md`에 기록한다. FR-03, FR-04, FR-06

## 5. US3 · 한 장과 묶음 (P3)

- [X] T012 [P] [US3] `src/lib/card/BundleHandle.svelte`와 `src/lib/card/card.test.ts`에서 두 장 이상일 때 손잡이를 표시하고 사진 한 장과 묶음 전체의 ID를 구분한다. FR-05
- [ ] T013 [P] [US3] `src-tauri/src/storage/bundle.rs`와 `src-tauri/src/platform/drag.rs`에 순번 파일명과 전체 파일 확인을 구현한다. 하나가 없을 때 부분 전달이 없고 이전 전달 경로가 유지되는지 시험한다. FR-05, FR-06
- [ ] T014 [US3] `tests/fixtures/`의 3장·5장 시료로 SC-04를 검증하고 `results.md`에 수신 내용과 파일명 대응을 남긴다. FR-05

## 6. 환경별 검증

- [ ] T015 `src-tauri/src/platform/drag.rs`의 macOS·Linux 창 연동을 검토한다. `quickstart.md`의 SC-01~04를 Windows, macOS, X11, GNOME Wayland, KDE Wayland로 나누어 `results.md`에 기록한다. 미시험 조합은 지원 확정에서 제외한다.

**의존 순서**　T001 → T002 → (T003, T004) → (T005, T006) → T007 → T008. US2는 US1의 카드와 시료를 사용한다. T009와 T010 이후 T011을 수행한다. US3는 T012와 T013을 함께 끝낸 뒤 T014에서 확인한다. T015는 각 환경에서 구현된 시나리오부터 시작할 수 있다.
