# 005 · 자동 업데이트 작업 목록

[명세](spec.md) · [계획](plan.md) · [조사](research.md) · [데이터 모델](data-model.md) · [카드 계약](contracts/ipc.md) · [배포 계약](contracts/release.md) · [시험](quickstart.md) · [결과](results.md)

체크는 해당 작업과 검증이 끝난 뒤에만 한다. [P]는 선행 작업 완료 후 서로 다른 파일에서 병행할 수 있다는 뜻이다. 실제 공개는 이 목록에서 승인하지 않는다.

구현과 시험 작성 작업은 코드·정적 검사와 실행한 모의 시험을 기준으로 표시했다. Rust 실행이 필요한 상태 전이·실패 주입·가짜 시계 판정은 T003·T017·T021에 남겨 두었다. T028은 워크플로 소스와 로컬 차단 시험을 마쳤고 실제 실행은 남았다. [검증 기록](results.md)의 미시험 항목은 별도다.

## 1. 준비

- [ ] T001 `src-tauri/Cargo.toml`, `scripts/doctor.mjs`에 005용 Windows 의존성과 도구 검사를 추가한다. `package-lock.json`, `src-tauri/Cargo.lock`을 실제 도구로 생성·검토하고 004 검사와 호환성을 확인한다. FR-007, FR-011
- [X] T002 `src-tauri/tauri.windows.conf.json`, `scripts/verify-project.mjs`에서 시험용 및 공개용 설정을 구분하고 플러그인 직접 호출·비승인 운영 주소·키가 섞인 빌드를 거부한다. FR-005, FR-007

## 2. 공통 기반

- [ ] T003 [P] `src-tauri/src/domain/update.rs`에 data-model.md의 `Attempt.id`, `Attempt.phase`, `Attempt.seq`, `Attempt.error`를 구현한다. 늦은 이벤트와 중복 승인 거부를 검사한다. FR-001, FR-008, FR-010
- [X] T004 [P] `src/lib/ipc/update.ts`, `src/lib/ipc/index.ts`에 contracts/ipc.md의 요청·응답 타입과 상태 재조회 처리를 정의한다. FR-001, FR-006
- [X] T005 `src-tauri/src/app/update.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`, `src-tauri/build.rs`, `src-tauri/capabilities/updates.json`, `scripts/verify-project.mjs`에 카드 전용 명령 등록과 호출자 검증을 연결한다. 미구현 동작은 거부하고 기존 창 권한을 회귀 검사한다. FR-001, FR-005, FR-008

## 3. US1 · 버전 확인과 연기 (P1)

**목표** 앱 종료 없이 수동으로 버전을 판별한다. **독립 시험** 두 진입점에서 6가지 응답과 0.1.9 → 0.1.10을 확인한다.

- [X] T006 [P] [US1] `src-tauri/src/domain/update/tests.rs`에 버전 비교와 대상·중복 요청 시험을 작성한다. FR-001, FR-002, SC-001
- [X] T007 [P] [US1] `src/lib/update/check.test.ts`에서 카드의 상태 표시, 트레이 재호출, 연기와 오프라인 재시도를 모의 시험한다. FR-001, FR-005, SC-001, SC-003
- [X] T008 [US1] `src-tauri/src/domain/update.rs`와 `src-tauri/src/platform/update.rs`에 data-model.md의 `Release.version`, `Release.target`, `Release.url`, `Release.notes`를 적용한다. 메타데이터 제한, 주소 검증, 공개 상태 판정을 구현한다. FR-002, FR-005, SC-001
- [X] T009 [US1] `src-tauri/src/app/update.rs`, `src-tauri/src/commands.rs`, `src-tauri/src/platform/desktop.rs`에서 수동 조회와 상태별 트레이 표시를 연결한다. FR-001, FR-002, SC-001
- [X] T010 [US1] `src/lib/update/UpdatePanel.svelte`, `src/lib/desktop/Controls.svelte`, `src/App.svelte`에 현재 버전, 변경 내용, 연기, 재시도를 표시하고 트레이가 없는 경우를 확인한다. FR-001, SC-001

## 4. US2 · 내려받기와 승인 후 설치 (P1)

**목표** 사용자가 승인한 파일만 설치하고 진행 중인 캡처와 수신 중인 사본을 보호한다. **독립 시험** 시험 파일과 가짜 설치기로 취소·연속 입력·작업 경합을 재현하고 실제 갱신은 T031에서 판정한다.

- [X] T011 [P] [US2] `src-tauri/src/app/update/tests.rs`에 취소, 설치 재확인 중 새 촬영, 중복 승인, 전달 보호 기록 실패, 재시작 인자 시험을 추가한다. FR-006, FR-008, FR-009, SC-004, SC-006
- [X] T012 [P] [US2] `src/lib/update/install.test.ts`에서 진행률, 취소, 닫기, 목록 초기화 안내, 명시적 승인과 보류 후 재승인을 시험한다. FR-006, FR-008, SC-004
- [X] T013 [US2] `src-tauri/src/platform/update.rs`와 `src-tauri/src/app/update.rs`에 data-model.md의 `Release.signature`, `Attempt.progress`를 적용한다. 취소 가능한 다운로드와 서명 검증, 설치 직전 배포 정보 재조회 및 대조를 구현한다. FR-006, FR-007, FR-012, SC-005
- [X] T014 [US2] `src-tauri/src/storage/update.rs`, `src-tauri/src/app/mod.rs`에서 data-model.md의 `Restart.expectedVersion`, `Restart.previousVersion`을 원자적으로 기록하고 기존 PNG 유예를 단축하지 않는 설치 준비 절차를 구현한다. FR-008, FR-009, SC-006
- [X] T015 [US2] `src-tauri/src/domain/mod.rs`, `src-tauri/src/app/update.rs`, `src-tauri/src/app/desktop.rs`, `src-tauri/src/lib.rs`에서 작업 시작과 설치 예약을 직렬화하고 재시작 시 버전·카드 준비 여부와 촬영 인자 억제를 확인한다. FR-008, FR-009, SC-004, SC-006
- [X] T016 [US2] `src-tauri/src/commands.rs`, `src/lib/ipc/update.ts`, `src/lib/update/UpdatePanel.svelte`에 받기·취소·설치 요청과 진행 표시, 연기, 재시작 경고를 연결한다. FR-006, FR-008, SC-004

## 5. US3 · 실패와 복구 (P1)

**목표** 설치 전 실패가 기존 작업에 영향을 주지 않도록 하고 종료 이후에는 외부 복구 수단을 제공한다. **독립 시험** 오류를 단계별로 주입해 잘못된 성공 표시와 자동 재설치가 없는지 확인한다.

- [ ] T017 [P] [US3] `src-tauri/src/platform/update/tests.rs`에서 서명·버전 불일치, 파일 변조, 대상 변경·철회, 재조회 실패, 공간 부족과 끊김을 시험한다. FR-007, FR-010, FR-012, SC-005
- [X] T018 [P] [US3] `src/lib/update/recovery.test.ts`에 설치 취소·새 버전 실행 실패와 재시도 안내 시험을 추가한다. FR-009, FR-010, SC-007
- [X] T019 [US3] `src-tauri/src/app/update.rs`, `src-tauri/src/storage/update.rs`, `src-tauri/src/platform/update.rs`에 설치 전 부분 파일 정리, 승인 폐기, 잠금 해제, 종료 이후 복구 판정과 로그 제한을 구현한다. FR-005, FR-007, FR-010, SC-003, SC-005, SC-007
- [X] T020 [US3] `src/lib/update/UpdatePanel.svelte`와 `docs/RELEASE.md`에서 오류별 안내와 앱 외부에서 읽을 수 있는 수동 복구 절차를 제공하고 실패한 설치를 반복하지 않는지 확인한다. FR-010, SC-007

## 6. US4 · 선택형 자동 확인 (P2)

**목표** 사용자가 동의한 경우에만 주기적으로 확인한다. **독립 시험** 가짜 시계와 창 상태를 사용해 재실행·절전·오프라인 동작을 검증한다.

- [ ] T021 [P] [US4] `src-tauri/src/domain/update/schedule_tests.rs`에서 24시간 전후, 첫 실패, 절전 복귀, 시계 변경, 설정 전환과 수동 요청 중첩을 시험한다. FR-003, FR-004, SC-002
- [X] T022 [P] [US4] `src/lib/update/preferences.test.ts`에 토글과 무초점 알림 시험을 추가한다. FR-004, SC-003
- [X] T023 [US4] `src-tauri/src/storage/update.rs`, `src-tauri/src/app/update.rs`에 data-model.md의 `Preferences.enabled`, `Preferences.lastAttemptUtc`를 적용하고 저장 실패와 예약 시각 복구를 처리한다. FR-003, FR-004, SC-002
- [X] T024 [US4] `src-tauri/src/commands.rs`, `src-tauri/src/platform/desktop.rs`, `src/lib/update/UpdatePanel.svelte`에서 자동 확인 설정을 연결하고 조용한 상태 표시와 수동 요청 독립성을 확인한다. FR-003, FR-004, FR-005, SC-002, SC-003

## 7. US5 · 배포 승인과 철회 (P2)

**목표** 검증 완료된 후보만 승인 대상으로 제공한다. **독립 시험** 외부 공개 없이 정상·실패 후보 두 개의 승인 전후와 철회를 재현한다.

- [X] T025 [P] [US5] `tests/release/update.test.js`에 버전·해시·두 서명·실측표 불일치, 잘못된 대상, 같은 태그 재사용 및 철회 시험을 추가한다. FR-011, FR-012, SC-008
- [X] T026 [P] [US5] `tests/release/update-feed.mjs`에 시험 원점 전용 응답과 정상·누락·철회·전송 중단 시나리오를 준비한다. 사용자 정보와 키를 기록하지 않는다. FR-005, FR-012, SC-003, SC-005, SC-008
- [X] T027 [US5] `scripts/update-release.mjs`, `scripts/release-windows.mjs`, `scripts/verify-candidate.mjs`에서 data-model.md의 `Candidate.digest`, `Candidate.status`에 따라 네 파일을 묶고 승인 기록·실측·철회 상태를 대조한다. FR-011, FR-012, SC-008
- [ ] T028 [US5] `.github/workflows/update-candidate.yml`에서 지정 버전 검사와 비공개 후보 준비를 자동화한다. 키 없는 검사, 별도 서명 단계와 수동 공개 권한을 분리하고 실제 게시 없이 실패 시 차단을 검증한다. FR-011, FR-012, SC-008

## 8. 통합과 공개 전 점검

- [X] T029 `scripts/verify-project.mjs`, `tests/ui/dom.mjs`에서 001~004 회귀와 005 명령·권한, 요청에 금지 정보가 없는지, 설정·기록 분리와 오프라인 사용을 검사한다. FR-005, SC-003
- [ ] T030 `specs/005-auto-update/results.md`에 quickstart.md의 SC-001, SC-002, SC-003, SC-004, SC-005, SC-007, SC-008 자동 및 실측 결과를 나누어 기록한다. FR-001, FR-003, FR-005, FR-007, FR-010, FR-012
- [ ] T031 `specs/005-auto-update/quickstart.md` 4절을 독립적으로 3회 수행해 양쪽 해시, 899초 지연 읽기, 재시작·설정·최근 목록·사용자 파일을 `specs/005-auto-update/results.md`에 기록한다. FR-008, FR-009, SC-006
- [X] T032 `README.md`, `docs/PRIVACY.md`, `docs/RELEASE.md`, `docs/VERIFICATION.md`에 실제 검증 범위와 복구·철회 안내를 반영한다. 승인된 주소만 기재하고 미시험 환경은 보류한다. FR-005, FR-010, FR-011, FR-012, SC-008

## 의존성과 병행 예시

1. T001 → T002 → T003·T004 → T005가 공통 기반이다. 각 단계에서 시험을 먼저 작성한 뒤 같은 파일을 바꾸는 구현은 번호순으로 진행한다.
2. US1(T006·T007 병행) → US2(T011·T012 병행) → US3(T017·T018 병행) 순서로 수동 갱신을 완성한다.
3. US4(T021·T022 병행)는 US1부터 독립 시험이 가능하다. US2·US3과 공유하는 조정기와 화면 변경은 순차 병합한다. US5(T025·T026 병행)는 공통 기반 이후 별도 파일에서 준비할 수 있다.
4. T029는 모든 사용자 장면을 연결한 뒤 수행한다. T030·T031의 실제 설치 시험에는 004 T011과 005 시험용 두 버전이 필요하다. 둘 다 같은 결과 파일을 사용하므로 순서대로 기록한다. 마지막은 T032다.

**첫 검증 범위**는 T001~T010이다. 수동 확인과 연기까지 검증하고 이후 단계에서 설치 권한과 실기기 결과를 추가한다. 모의 통과만으로 실측 항목을 완료 처리하지 않는다.
