# 006 · Iced 전환 검증 작업

[명세](spec.md) · [계획](plan.md) · [조사](research.md) · [상태 모델](data-model.md) · [입력·송신](contracts/desktop.md) · [성능](contracts/benchmark.md) · [갱신](contracts/upgrade.md) · [검증 절차](quickstart.md) · [결과](results.md)

구현 진척과 실기기 수신 여부는 [결과](results.md)에 나눠 기록한다. 각 시험을 실제로 마친 뒤에만 체크한다. [P]는 선행 작업 완료 후 서로 다른 파일에서 병행 가능한 항목이다. 경로는 저장소 루트를 기준으로 쓴다.

**현재 위치** T002~T007·T013·T019·T031·T032의 구현과 자동 시험을 마쳤다. Windows 사용자가 영역 캡처, ‘한 장 더’와 여러 장 구성을 확인했다. T001 기준판 재현, T008 외부 수신, T015~T018과 T020~T022의 환경별 구현·실측, T033 편집 결과 실측은 별도로 남아 있다. [일곱 기능의 이전 범위](plan.md#기능별-이전-범위)를 참고한다.

## 1. 비교 준비

- [ ] T001 `specs/006-iced-migration/results.md`에 한시적 실험 범위와 중단 조건, 005와 007을 포함한 기준 소스, 도구·잠금 파일 식별값, 성능 기준 합의값, 기존판 재현 결과를 남긴다. `docs/RELEASE.md`의 잠금 빌드가 불가능하면 원인부터 기록한다. FR-005, FR-010
- [X] T002 `scripts/verify-project.mjs`와 `tests/release/tools.test.js`에 기본판 유지, 호스트 동시 선택·무선택 거부, 개발 시료·비승인 갱신 설정 혼입 방지 검사를 먼저 정의한다. FR-008, FR-010

## 2. 공통 기반

- [X] T003 `src-tauri/Cargo.toml`, `src-tauri/build.rs`, `src-tauri/src/lib.rs`에서 [data-model.md](data-model.md)의 `Host.variant`를 적용한다. Tauri 플러그인과 빌드 의존성을 분리하고 기존 권한·채널 검사 및 잠금 파일을 확인한다. FR-005, FR-008
- [X] T004 `src-tauri/src/app/core.rs`와 `src-tauri/src/commands.rs`에서 작업 예약·완료·파일 참조를 호스트와 분리한다. `src-tauri/src/domain/tests.rs`에서 두 경로의 동일 입력과 상태 전이를 대조한다. FR-001, FR-002, FR-006
- [X] T005 `src-tauri/src/iced_ui/mod.rs`에서 [data-model.md](data-model.md)의 `Window.key`, `Window.role`, `Window.phase`를 구현한다. 폐기 세대와 잘못된 역할을 거부하고 시료용 카드의 생성·닫기를 검증한다. FR-003, FR-004, FR-007

## 3. US1 · 실제 파일 송신 (P1)

**독립 시험** 합성 시료 카드에서 가운데 사진과 전체 묶음을 실제 폴더와 브라우저로 보낸다. SC-001을 기준으로 삼는다.

- [X] T006 [US1] `src-tauri/src/app/core/tests.rs`와 `src-tauri/src/iced_ui/tests.rs`에 잘못된 선택, 버튼 입력, 중복·지연 콜백, 시작 실패, 유예 단축 방지 시험을 추가한다. FR-001, FR-002
- [X] T007 [US1] `src-tauri/src/iced_ui/card.rs`와 `src-tauri/src/app/core.rs`에 [data-model.md](data-model.md)의 `Gesture.origin`, `Transfer.attemptId`, `Transfer.selection`, `Transfer.phase`를 적용한다. 디버그 카드와 송신 경계, 복사 전용 동작, 종료 정산을 연결한다. FR-001, FR-002, FR-007
- [ ] T008 [US1] `src-tauri/src/platform/native/windows.rs`에서 원래 카드 핸들로 송신하고 `tests/receiver/index.html`과 탐색기에서 1·3장, 취소 후 재시도를 확인한다. `specs/006-iced-migration/results.md`에 Windows 첫 실측을 남긴다. FR-001, FR-002
- [ ] T009 [P] [US1] `src-tauri/src/platform/native/macos.rs`에서 원래 마우스 이벤트와 메인 스레드 송신을 연결하고 Finder와 브라우저에서 첫 실측을 수행한다. FR-001, FR-002
- [ ] T010 [P] [US1] `src-tauri/src/platform/native/x11.rs`에서 Xdnd 송신과 선택 데이터 요청·종료를 처리하고 Thunar와 브라우저에서 첫 실측을 수행한다. FR-001, FR-007
- [ ] T011 [P] [US1] `src-tauri/src/platform/native/wayland.rs`에서 원래 표면과 유효 입력 일련번호 확보부터 검증한다. 실패 시 대체 입력을 만들지 않는다. GNOME·KDE 각각 파일 관리자와 브라우저에서 실측한다. FR-001, FR-002, FR-007
- [ ] T012 [US1] `specs/006-iced-migration/results.md`에 다섯 환경의 실제 입력·수신 증거를 모은다. `specs/001-native-file-drag/quickstart.md`의 1·3·5장, 취소, 오류, 지연 읽기와 899초 검증을 수행한다. FR-001, FR-002, FR-010

**판정 기준** 한 환경이라도 전달과 재시도 증거가 없으면 기본판 전환을 보류한다. Windows 후보 구현은 실기기 검증과 병행한다.

## 4. US2 · 상주와 즉시 호출 (P1)

**독립 시험** 시험 패턴으로 첫 호출과 반복 호출을 비교한다. SC-002·003·004를 각각 검증한다.

- [X] T013 [P] [US2] `src-tauri/src/app/core/launch_tests.rs`·`src-tauri/src/iced_ui/tests.rs`·`src-tauri/src/platform/capture.rs`에서 준비 전 요청, 재실행·키 반복, 창 세대 변경, 모니터 변경과 취소를 시험한다. FR-003, FR-004
- [ ] T014 [P] [US2] `tests/iced/benchmark.ps1`에 `specs/006-iced-migration/contracts/benchmark.md`의 프로세스 귀속, 메모리·CPU 수집, 프레임 시각 대조, 실행별 집계와 누락 검사를 준비한다. FR-005, FR-010
- [ ] T015 [US2] `src-tauri/src/app/desktop.rs`, `src-tauri/src/app/mod.rs`, `src-tauri/src/platform/window.rs`와 `src-tauri/src/iced_ui/mod.rs`에서 [data-model.md](data-model.md)의 `Host.pending`, `Host.reachable`에 따라 B와 C의 지연 생성·복귀를 구현하고 A의 동작이 동일한지 확인한다. FR-004, FR-005
- [ ] T016 [P] [US2] `src-tauri/src/platform/native/desktop.rs`에 사용자별 단일 소유자, 재호출 전달, 트레이, 키 등록·충돌·포털 종료와 실행기 대체 경로를 연결한다. `src-tauri/src/platform/native/window.rs`에서 모니터별 작업 영역과 카드의 위치·초점·투명 창 수명을 관리한다. FR-003, FR-004
- [ ] T017 [P] [US2] `src-tauri/src/platform/native/selection.rs`, `src-tauri/src/platform/capture.rs`, `src-tauri/src/iced_ui/work.rs`에서 장치 좌표·포털·오버레이 제거·취소 복구를 연결하고 한 장 더 촬영과 썸네일 준비를 검증한다. FR-003, FR-005
- [ ] T018 [US2] `specs/006-iced-migration/results.md`에 환경별 영역·실행 결과와 Windows A/B/C 예비 측정, 100회 반복 결과를 기록한다. 두 대조군에 대한 SC-004 판정을 각각 남긴다. FR-003, FR-004, FR-005, FR-010

**판정 기준** 성능 개선 판단은 T018의 양쪽 대조군 측정 후에 내린다. Windows 후보의 기록·편집·설치 준비는 병행할 수 있다.

## 5. US3 · 접기와 다시 열기 (P2)

**독립 시험** 시계와 여섯 작업을 준비해 접기·만료, 한 장 제거, 클립보드와 종료를 검사한다. SC-005를 검증한다.

- [X] T019 [US3] `src-tauri/src/iced_ui/tests.rs`에서 가짜 시계로 접기, 조작 중 예외, 선택 복원, 만료, 늦은 썸네일 조회, 구세대 입력, 제거 중 전달을 시험한다. FR-002, FR-006
- [ ] T020 [P] [US3] `src-tauri/src/iced_ui/card.rs`와 `src-tauri/src/iced_ui/recent.rs`에서 접기·재호출·사진 제거·묶음 상한과 키보드 탐색, 장수 표시, 테마, 동작 줄이기를 완성한다. FR-006
- [ ] T021 [P] [US3] `src-tauri/src/platform/native/clipboard.rs`에서 사용자 요청으로만 선택 사진 원본을 쓰고 `src-tauri/src/storage/cleanup.rs`에서 창을 닫아도 유예가 유지되는지 검증한다. FR-002, FR-007
- [ ] T022 [US3] `specs/003-card-history/quickstart.md`를 수행하고 `specs/006-iced-migration/results.md`에 재호출, 오프라인 전달, 명시적 복사와 종료 후 기록 소멸 결과를 남긴다. FR-006, FR-007, FR-010

## 6. US4 · 설치와 갱신 (P2)

**독립 시험** 모의 실패를 주입하고 같은 제품 ID로 격리한 시험 계정에서 두 갱신 경로를 확인한다. SC-006을 검증한다.

- [ ] T023 [P] [US4] `src-tauri/src/app/update/tests.rs`에 호스트 공통 모의 전송, 취소, 재확인 중 작업 시작·종료, 표식 실패, 중복 승인과 복구 시험을 추가한다. FR-008, FR-009
- [ ] T024 [P] [US4] `tests/release/iced-upgrade.test.js`에 채널 혼입, 구판 호출 인자, 패키지·서명·게시자·상위 버전 불일치, 철회와 재기동 거부 시험을 정의한다. FR-008, FR-009
- [ ] T025 [US4] `src-tauri/src/app/update.rs`와 `src-tauri/src/platform/update.rs`에서 Tauri 결합을 분리한다. [data-model.md](data-model.md)의 `Install.approval`과 기존 설정·재시작·유예 저장을 같은 작업 조정기에 연결한다. FR-008, FR-009
- [ ] T026 [P] [US4] `src-tauri/src/iced_ui/updates.rs`에 005 카드 동작 여섯 개, 트레이 진입, 자동 확인과 연기·설치 승인·오류 복구를 연결한다. FR-007, FR-008
- [ ] T027 [P] [US4] `src-tauri/src/platform/native/install.rs`, `src-tauri/windows/iced.nsi`와 `scripts/release-windows.mjs`에 사용자별 설치, 게시자·서명 확인, 구판 인자 호환과 재기동 처리를 구성한다. FR-008, FR-009
- [ ] T028 [US4] 004 T011·005 T031 확인 뒤 `specs/006-iced-migration/contracts/upgrade.md`의 두 경로를 각 3회 실측한다. `specs/006-iced-migration/results.md`에 복구와 899초 수신, 제거 후 파일 보존을 기록한다. FR-008, FR-009, FR-010

## 7. US5 · 편집과 합치기 (P2)

**독립 시험** [007 검증 절차](../007-photo-tools/quickstart.md)에서 원본과 결과를 번갈아 전달하고 복귀·삭제 후에도 두 파일을 읽는다. 신규 항목의 ID는 기존 작업 번호를 유지하기 위해 T031부터 부여한다.

- [X] T031 [US5] `src-tauri/src/app/core/tests.rs`에서 한 장 가리기와 양 방향 합치기 후 전달할 PNG, 구버전·전체 묶음 거부, 원본 복귀와 드롭 유예를 두 빌드에서 대조한다. FR-001, FR-002, FR-011
- [X] T032 [US5] `src-tauri/src/iced_ui/editor.rs`와 `src-tauri/src/iced_ui/card.rs`에 한 장·묶음 초안, 화살표·가림, 실행 취소·다시 실행, 키보드, 크기 제한과 원본 노출 확인을 연결한다. 공통 조정기로 결과를 만들고 늦은 완료와 작업 경합을 거부한다. FR-006, FR-007, FR-011
- [ ] T033 [US5] Iced 후보에서 [007 SC-001~006](../007-photo-tools/spec.md)을 확인한다. `specs/006-iced-migration/results.md`에 합성 패턴 픽셀 대조와 환경별 복사·드롭·복귀·899초 수신을 분리해 기록한다. FR-002, FR-010, FR-011

## 8. 통합과 결정

- [ ] T029 완성판으로 `specs/006-iced-migration/quickstart.md`의 실제 촬영·전달과 001~005 및 007 필수 회귀를 반복하고 `specs/006-iced-migration/results.md`에 시제품과 구분한 SC-001~003·005·006·008 근거를 남긴다. FR-001~009, FR-011
- [ ] T030 `specs/006-iced-migration/results.md`에 완성판 SC-004 재측정과 SC-007 최종 판정, 기존판 복귀 재현 결과, 기술 기준 변경 영향을 정리한다. 미시험·실패가 있으면 보류 사유를 명시한다. 기본판 교체와 공개는 수행하지 않는다. FR-005, FR-010

## 의존성과 병행 예시

- 첫 단위는 T001~T008이다. Windows 카드에서 실제 파일을 건넬 수 있는지 판단한다. 이것만으로 전환을 결정할 수 없다.
- Windows에서 T008 실측과 T013~T017, T019~T021, T031~T032 구현을 우선한다. macOS·Linux는 이어서 T009~T011을 수행하고, T012에서 다섯 환경의 증거를 합친다.
- US2는 T013·T014를 병행할 수 있다. T015 후 T016·T017을 분리하고 T018에서 통합한다. 계측 도구 준비만 US1과 병행할 수 있다.
- US3은 T019 후 T020·T021을 병행하고 T022에서 대조한다.
- US4는 T023·T024를 병행한다. T025 후 T026·T027을 나누고 T028은 선행 설치 증거가 있을 때 수행한다.
- T031 뒤 Windows 카드에 T032를 연결한다. T033 실측은 T029의 선행 조건이다.
- T029 → T030 순서로 닫는다. 중간 단계에서 중단하면 그 시점의 관찰과 보류 사유만 결과표에 남기고 미실행 항목은 체크하지 않는다.
