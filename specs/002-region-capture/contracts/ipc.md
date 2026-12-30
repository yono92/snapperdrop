# 002 · 촬영 계약

- 카드의 `begin_capture({ mode: "new" })` 또는 `begin_capture({ mode: "append", jobId, revision })`가 `{ requestId }`를 받는다.
- 해당 모니터의 로컬 `selection-*` 창만 `submit_region({requestId,rect:{x1,y1,x2,y2}})` 또는 `cancel_region({requestId})`을 호출할 수 있다. 사각형은 해당 창 안의 논리 좌표다.
- `capture-finished`는 `{requestId,seq,outcome,code?}`를 전달한다. 취소, 완료, 실패를 구분한다. 실패는 권한 거부, 미지원, 화면 변경, 저장 실패를 구분한다. `state-changed` 수신 시 최신 작업을 읽는다.
- 사진 경로, 임의 URI, 사용자 제공 배율, 전역 좌표 입력은 허용하지 않는다.
- Rust가 각 창 초기화 때 물리 크기, 캡처 API의 좌표 범위, 모니터 배율을 읽기 전용으로 제공한다. 반올림된 웹뷰 너비 대신 이 크기로 경계를 제한한다. 요청에는 모니터 논리 좌표만 담는다. 선택 도중 웹뷰 배율이 바뀌면 취소하고, 장치 좌표로 정확히 환산할 수 없으면 `PIXEL_ALIGNMENT`를 돌려준다.
