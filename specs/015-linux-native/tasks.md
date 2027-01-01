# 구현과 확인

- [x] L1 · [선택기](../../src/platform/native/linux/selection.rs)를 구현하고 Xvfb에서 역방향 선택과 화소를 대조한다.
- [x] L2 · [포털](../../src/platform/native/linux/portal.rs)의 지원 판정, 원본 보존, 실패와 재시도를 검증한다.
- [x] L3 · [X11 키 등록](../../src/platform/native/linux/keys.rs) 충돌과 인스턴스 전달을 검증하고 Wayland 단축키와 상태 메뉴를 연결한다.
- [x] L4 · [Xdnd](../../src/platform/native/linux/xdnd.rs)와 [Wayland](../../src/platform/native/linux/wayland.rs)에서 수신과 복사를 시험한다.
- [ ] L1–L4 · [남은 환경별 확인](results.md)을 수행한다.
