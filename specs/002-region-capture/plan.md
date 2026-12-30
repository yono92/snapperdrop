# 구현 계획 · 002 영역 촬영

2026-12-30 · main · [명세](spec.md)

## 요약

카드의 명시적 요청으로만 촬영한다. 요청마다 선택 창과 모니터를 연결하고 원본 PNG와 썸네일이 모두 준비된 경우에만 한 번 반영한다. 001의 합성 시료는 개발용 실행 옵션으로 유지한다.

## 기술 맥락

Rust 1.92 이상, Tauri 2.13.1, xcap 0.11.0, Linux ashpd 0.14.3, Svelte 5, TypeScript. Windows 11을 먼저 검증하고 macOS·X11·Wayland 결과는 분리한다. 화면 하나에서 동시 요청 하나, 5장 이하로 제한한다. 디스크 작업과 포털 대기는 상태 잠금 밖에서 수행한다. Rust와 Vitest 자동 검사, 배율별 수신 시험을 구분한다.

## 공통 원칙 검토

| 원칙 | 설계 전후 판단 |
| --- | --- |
| I | 사용자가 지정한 사각형만 캡처하고 승인 경로가 없으면 종료한다. |
| II | 추가만 부모 작업을 사용한다. 새 작업은 독립한다. |
| III | Rust가 실제 창·요청·배율·경계를 확인한다. 사진 경로와 시스템 오류를 숨긴다. |
| IV | 준비 실패 시 새 사본만 회수하고 기존 카드와 전달 파일을 보존한다. |
| V | [검증 절차](quickstart.md)에 OS와 세션별 근거를 남긴다. |

## 구조

[기술 선택](research.md) · [모델](data-model.md) · [계약](contracts/ipc.md) · [작업](tasks.md)

- `src-tauri/src/domain/region.rs`는 배율과 좌표를 계산한다.
- `src-tauri/src/app/capture.rs`가 요청을 소유하고 `platform/capture.rs`와 `platform/portal.rs`가 촬영을 맡는다.
- `src/lib/selection/`은 포인터·키보드 입력만 담당한다. Rust가 앱 소유 폴더에 PNG를 게시한다.

## 복잡도

다른 OS의 제약은 어댑터에서 구분한다. 미시험 환경은 출시 대상 확정에서 제외한다.
