# 구현 계획 · 003 카드와 최근 작업

main · 2026-12-30 · [명세](spec.md)

## 요약
Rust의 최근 작업 목록과 Svelte 카드를 연결한다. TTL과 파일 유예를 분리하고 복사·제거 요청을 한 번에 하나만 처리한다.

## 기술 맥락
Windows 11 우선 데스크톱 앱. Rust 1.92+, Tauri 2, clipboard-manager 2.5.0, Svelte 5와 TypeScript. 5×5장 한도이고 영구 사진 DB가 없다. 만료는 단조 시계, 화면은 이벤트와 버전이 있는 스냅샷을 사용한다. 축소본만 캐시한다. Rust 단위 시험, Vitest와 실기기 수신 절차를 분리한다.

## 공통 원칙 검토
I. 복사 버튼에서만 쓰기를 요청한다. II. 단일 작업 안에서 순번과 선택을 검증한다. III. 경로가 없는 계약과 Rust 상태를 유지한다. IV. 유예 중 사본과 숨김·만료를 분리한다. V. 환경별 클립보드와 읽기 시험을 기록한다. 설계 전후 예외 없음.

## 구조
`src-tauri/src/domain/mod.rs`의 순수 규칙을 `app/mod.rs`에서 저장소와 연결한다. `src/lib/card/`와 `src/lib/recent/`에 표시 책임을 나눈다.

[선택 근거](research.md) · [모델](data-model.md) · [계약](contracts/ipc.md) · [절차](quickstart.md) · [작업](tasks.md)
