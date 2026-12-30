# 001 · 데이터 모델

| 필드 | 검증 규칙 |
| --- | --- |
| `Job.revision` | 작업별 증가 정수. 요청값이 현재 값과 일치해야 한다. |
| `Job.orderedPhotoIds` | 서로 다른 ID 1~5개. 같은 작업의 촬영 순서를 유지한다. |
| `Photo.pngRef` | Rust 내부의 앱 소유 파일 참조. 완성된 원본 크기 PNG만 허용한다. |
| `DragAttempt.kind` | single은 소속된 한 장, bundle은 두 장 이상인 현재 묶음 전체다. |
| `DragAttempt.photoIds` | 중복·누락·다른 작업·순서 변경을 거부한다. |
| `DragAttempt.phase` | reserved → active → dropped 또는 cancelled 또는 failed. 시작 실패는 reserved에서 failed로 간다. 동시에 활성화되는 시도는 하나다. |
| `FileLease.keepUntil` | 드롭 직후부터 15분을 시험값으로 쓴다. 이전 유예보다 짧아지지 않는다. |
| `FileLease.activeReaders` | 음수가 될 수 없다. 활성 참조가 있으면 삭제하지 않는다. |

최근 기록의 10분 만료와 전달 유예는 독립적이다. 유예와 모든 참조가 끝나고 앱 소유가 확인된 경우에만 정리한다.

`activeReaders`는 Rust가 확보한 전달 참조 수다. 외부 앱의 파일 열기 여부는 관찰할 수 없으므로 드롭 시점부터 별도 유예를 둔다. 앱 종료 시 유예 중인 세션의 소유권 표식과 만료 시각만 남기고 재시작할 때 사진 목록을 복원하지 않는다. 파일이 잠겨 있으면 다음 정리 때 재시도한다.
