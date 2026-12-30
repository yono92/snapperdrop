# 004 · 실행과 카드 계약

- 실행 파일 인자는 없음, `--capture`, `--recent` 중 하나다. 인자가 없으면 첫 실행 시 카드를 표시하고 재실행 시 최근 작업을 연다. 시험 시료 옵션은 디버그 빌드의 최초 실행에서만 허용한다.
- 카드가 구독을 완료한 뒤 `card_ready({})`로 최초 실행 대기 요청을 한 번 비운다. 창을 다시 로드해도 첫 요청을 재실행하지 않는다.
- 카드의 `desktop_status({})`는 `{tray,wayland,capture,recent}`를 반환한다. 키마다 `{state,label,alternative}`를 반환한다. 이름이 없을 때는 null이다.
- 카드에서 `try_shortcut({action})`은 capture 또는 recent에 대응하는 대체 키를 요청한다. 키 문자열을 입력받지 않는다. `desktop-changed` 이벤트는 상태 재조회 신호다.
- 카드의 `quit_app({})`는 진행 중인 작업이 없을 때만 종료한다. 창 닫기는 작업을 지우지 않는다. 선택 창에는 이 권한을 부여하지 않는다.
