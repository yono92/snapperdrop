# 002 · 데이터 모델

| 필드 | 불변 조건 |
| --- | --- |
| `SelectionSession.requestId` | 단조 증가하며 한 번만 완료된다. |
| `SelectionSession.mode` | new 또는 append다. 추가 시 부모 작업과 최신 버전을 확인한다. |
| `SelectionSession.monitor` | Rust가 기록한 선택 창과 화면의 원점·크기·배율이다. 변경되면 중단한다. |
| `Region.rect` | 유한한 두 끝점을 한 화면에 제한한다. 내림·올림 후 너비와 높이는 양수다. |

대기 → 선택 → 이미지 준비 → 반영 → 대기. 어느 단계에서든 취소·오류 시 새 사진은 반영하지 않는다.
