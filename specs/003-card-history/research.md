# 003 · 기술 선택

- 작업당 최대 5장이므로 기존 PNG를 덮어쓰지 않고 변경된 순서의 새 전달 세트를 준비한다. 중간 실패 시 기존 작업과 유예 사본은 그대로 남긴다. 임시 파일의 정리는 세션 소유권을 확인한다.
- [공식 클립보드 플러그인](https://github.com/tauri-apps/plugins-workspace/blob/clipboard-manager-v2.5.0/plugins/clipboard-manager/src/desktop.rs)의 Rust 쓰기만 쓴다. 클립보드 읽기·감시·웹뷰 플러그인 권한을 부여하지 않는다.
- 화면은 별도의 자동 접기 타이머를 갖는다. 다시 연 카드와 취소한 드래그에서는 이 타이머를 해제한다.
