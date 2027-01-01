# Linux 실행 계약

[공통 실행](../../013-platform-separation/contracts/desktop.md) · [데스크톱 항목](../../../packaging/linux/io.github.yono92.SnapperDrop.desktop)

| 기능 | X11 | Wayland |
| --- | --- | --- |
| 영역 | Shape 윤곽, XRandR 검사, 확정한 사각형만 읽기 | Screenshot v3 이상에서 AvailableTargets에 AREA가 있을 때만 target 4 요청 |
| 단축키 | 기본 Ctrl+Shift+F9와 Ctrl+Shift+F10, 교체 실패 시 복구 | GlobalShortcuts 포털, v2 이상에서 시스템 설정 호출 |
| 클립보드 | 프로세스에서 선택 소유권 유지 | `wl-copy --type image/png`의 표준 입력에 쓰기 |
| 파일 | Xdnd v3–5, 복사와 완료 응답 | wl_data_device_manager v3, 카드의 포인터 입력과 완료 이벤트 |

Wayland에서 화면 전체 또는 X11로 대체 촬영하지 않는다. 포털이 반환한 로컬 파일만 읽고 시스템 원본은 남긴다. StatusNotifierItem 호스트가 없는 환경에서는 `snapperdrop --recent`로 기존 카드를 열 수 있다.
