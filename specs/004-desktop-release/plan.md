# 004 · 데스크톱 실행과 배포 계획

2026-12-30 · `004-desktop-release` · [기능 명세](./spec.md)

## 요약
실행 인자, 두 전역 키와 트레이 메뉴가 같은 촬영·재호출 조정기를 쓴다. 화면을 숨겨도 돌아올 경로를 확보한다. 실행 중인 카드가 없다면 초기화 후 한 번만 요청을 처리한다. 공개 이전에 Windows 설치 후보의 무결성과 필수 시험을 확인한다.

## 기술 맥락
- Rust 1.92 이상, Tauri 2.13.1, Svelte 5, TypeScript, Node 22.12 이상과 npm을 사용한다. Windows 11 x64는 MSVC, Windows SDK와 WebView2가 필요하다.
- Rust에서 single-instance, global-shortcut, tray-icon을 등록한다. Wayland에서만 GlobalShortcuts 포털을 사용한다. IPC는 카드의 상태 조회와 지정한 대체 키 등록, 명시적 종료로 한정한다.
- 프로세스 하나, 촬영과 재호출 두 동작, 제어 명령마다 새 창 생성 0개가 목표다. 선택 창은 002가 전담한다. 활성 키는 메모리에 두며 재실행에 보존하지 않는다. 포털은 시스템의 선택을 따른다.
- 입력 분기·상태 변경은 Rust 시험으로, 키 표시와 오류 복구는 Vitest로 검증한다. Windows NSIS 설치와 핵심 경로는 별도로 시험한다. macOS와 Linux의 배포 결과도 나누어 남긴다.

## 헌법 검토

| 원칙 | 설계 시작 | 설계 완료 |
| --- | --- | --- |
| I 선택 | 명시적인 실행 경로만 추가 | 잘못된 인자, 재호출, 키 해제는 촬영하지 않음 |
| II 전달 단위 | 001의 선택 유지 | 진입점에 파일 및 묶음 인자 없음 |
| III 상태 | 등록 상태와 실행 분기만 Rust에서 소유 | 허용 명령과 상태만 직렬화, 경로 로그 없음 |
| IV 복구 | 종료와 닫기 구분 | 드래그 중 종료 차단과 003의 정리 호출 |
| V 근거 | Windows 먼저, 환경별 판정 | 설치 아티팩트, 시험표, 서명 구분 및 미실측 유지 |

## 구조
문서는 이 폴더의 `spec.md`, `research.md`, `data-model.md`, `contracts/ipc.md`, `quickstart.md`, `tasks.md`, `results.md`로 관리한다. 루트의 `src-tauri/src/domain/launch.rs`에서 명령을 해석하고 `src-tauri/src/app/desktop.rs`, `src-tauri/src/platform/`이 플랫폼을 연결한다. `src/lib/desktop/`은 대체 키와 상태 표시, `scripts/`와 `docs/RELEASE.md`는 설치 전 점검, 후보 빌드와 결과 기록을 담당한다.

## 복잡성
단일 앱 구조를 유지한다. 인증서가 없는 경우 내부 시험용 산출물로 분류한다. 외부 배포·업데이트 서버는 추가하지 않는다.
