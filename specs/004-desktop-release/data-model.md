# 004 · 데이터 모델

| 필드 | 값과 수명 |
| --- | --- |
| `Launch.action` | Capture 또는 Recent. 외부 경로와 추가 옵션은 허용하지 않음 |
| `Launch.ready` | 창과 상태가 준비되기 전에는 한 요청만 보류하고 준비 후 비움 |
| `Desktop.tray` | 메뉴 생성 성공 여부. 표시 보장과 구별 |
| `Desktop.wayland` | 시작 시 시스템 세션으로 결정 |
| `Desktop.capture`, `Desktop.recent` | 키 등록 상태, 표시 이름, 제안 키. 각 동작이 독립적으로 갱신됨 |
| `Release.version`, `Release.sha256` | 프로젝트와 후보 버전, 설치 파일 전체의 SHA-256 |
| `Release.signature` | 설치 프로그램 코드 서명 검사 상태. 무결성 해시와 구별 |

키 상태 변경은 목록과 촬영 세션을 바꾸지 않는다. 포털 종료 시 그 세션의 두 키만 사용할 수 없게 한다. 종료할 때 작업을 비우고 보호 중인 전달 파일만 유예한다.
