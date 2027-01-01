# 검증 기록

Windows에서 `cargo check --locked --offline --all-features --tests --target`으로 `aarch64-apple-darwin`과 `x86_64-apple-darwin`을 모두 검사했다. 전이 의존성 `block 0.1.6`에서 향후 Rust 호환성 경고가 발생했다.

미리보기 6에서 Apple Silicon과 Intel 각각의 GitHub 호스트로 링크, 테스트 실행, 합성 카드 표시와 시험용 ZIP 생성을 확인했다. [검증 기록](../../docs/VERIFICATION.md)에 실행 범위를 정리했다. 화면 기록 권한과 아래 실사용 시험, Developer ID 서명과 공증은 남아 있다.

- M1 · 권한 거부 후 재허용, Esc 취소, Retina와 외장 화면의 경계와 픽셀 크기, 선택 중 화면 분리.
- M2 · 메뉴의 두 언어와 재실행, 키 충돌과 변경, 다른 앱의 Cmd+C 유지.
- M3 · Finder 및 브라우저에 1·3·5장 드롭, 취소 후 재시도, 카드 종료 후 지연 읽기, 클립보드 이미지 대조.
