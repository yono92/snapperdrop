# 002 · 검증

1. [루트 준비 절차](../../README.md)를 따라 설정하고 `npm test`, `cargo test --manifest-path src-tauri/Cargo.toml`을 실행한다.
2. `npm run tauri -- dev`로 시작하고 [기준 패턴](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/region/index.html)을 브라우저 확대 100%로 연다. 시스템 배율 100·125·150%에서 검은 테두리까지 각각 256×160, 320×200, 384×240 물리 픽셀을 양방향과 모서리에서 선택한다. 각 10회 카드를 페이지의 수신 칸에 놓고 픽셀 오차와 자체 창 혼입을 대조한다. 200%에서는 추가로 512×320을 확인할 수 있다.
3. 추가 도중 Esc, 선택 창 닫기, 모니터 분리, 저장 실패를 각각 시도한다. 기존 작업과 순서가 보존되는지 확인한다.
4. macOS 권한과 GNOME·KDE의 영역 선택 가능 여부 및 거부 동작을 구분해 [결과](results.md)에 기록한다. 실제 사진·경로는 남기지 않는다.
