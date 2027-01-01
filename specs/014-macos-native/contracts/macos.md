# macOS 계약

기본 단축키는 캡처 Cmd+Shift+F9, 최근 Cmd+Shift+F10, 카드 복사 Cmd+C다. 화면 기록 권한이 없으면 요청하고, 거부 시 권한 안내로 돌아간다.

선택 명령은 `/usr/sbin/screencapture -i -s -x -t png <임시 경로>`다. 출력 파일이 없으면 취소로 처리한다. 성공한 로컬 PNG만 읽는다. 클립보드에 직접 캡처하지 않는다.

AppKit에서 왼쪽 버튼이 눌린 상태를 확인한 뒤 파일 드래그를 시작한다. 드롭과 취소를 구분한다. [공통 계약](../../013-platform-separation/contracts/desktop.md)
