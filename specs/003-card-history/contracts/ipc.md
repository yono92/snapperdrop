# 003 · 카드 전용 명령

- `get_snapshot`의 작업에 `expiresAt`(밀리초)을 추가한다. 실제 만료는 Rust 단조 시계로 결정한다.
- `show_recent({jobId?})`는 지정 작업 또는 최신을 펼친다. `hide_card({})`는 기록을 유지한다.
- `copy_photo`와 `remove_photo`는 `{jobId,revision,photoId}`, `forget_job`은 `{jobId,revision}`을 받는다. 이전 버전은 STALE_JOB, 다른 소속은 INVALID_SELECTION으로 거절한다.
- 새 촬영과 다시 열기를 구분한다. 화면 연결 때마다 스냅샷을 재조회하며 축소본 URL은 교체·해제 시 폐기한다.
