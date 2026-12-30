# 001 · 카드 IPC 계약

`card` 로컬 웹뷰만 호출한다. 모르는 필드와 경로 입력을 거부한다. Rust가 보유한 시료를 사용하며 실제 촬영 명령은 후속에서 추가한다.

| 호출 | 성공 결과 |
| --- | --- |
| `get_snapshot()` | `{seq,activeJobId,jobs,busy}`. 각 작업에 id, revision, photos가 있고 각 사진에는 id, widthPx, heightPx만 있다. |
| `read_thumbnail({jobId,photoId})` | 축소 PNG 바이트 |
| `start_drag({jobId,revision,kind,photoIds})` | 접수된 `{attemptId}` |
| `hide_card()` | 숨김 완료. 기록은 보존한다. |

```json
[
  {"jobId":"j1","revision":3,"kind":"single","photoIds":["p2"]},
  {"jobId":"j1","revision":3,"kind":"bundle","photoIds":["p1","p2","p3"]}
]
```

각 객체는 독립된 한 번의 요청이다. `state-changed`의 `{seq}`를 받으면 재조회한다. `drag-finished`는 `{attemptId,outcome,seq}`로 종료를 알린다. outcome은 dropped, cancelled, failed 중 하나다. 종료 이벤트를 먼저 받아도 같은 시도를 다시 활성화하지 않는다.

접수 전 거부는 `{code}`로 반환한다. FORBIDDEN, BUSY, STALE_JOB, INVALID_SELECTION, FILE_UNAVAILABLE, STORAGE_FAILED, DRAG_FAILED를 구별한다. 실패 시 외부로 파일을 일부만 전달하지 않는다. 경로·원본·OS 오류 문자열을 반환하지 않는다.

## 001의 경계

- 최근 목록이 없는 001에서는 만료 시각을 UI에 보내지 않는다. Rust의 작업 수명과 파일 유예는 독립적으로 계산한다.
- 허용한 네 명령 외에는 카드의 이벤트 구독·해제 권한만 부여한다. 호출 창은 Rust에서 확인한다. ID를 포함한 모든 입력은 최상위 객체로 검증한다.
- Rust에서 선택을 예약한 뒤 메인 스레드에 드래그를 요청한다. 예약 전 오류는 명령 오류다. 예약 이후의 네이티브 시작 오류는 `failed`, 취소 또는 식별 가능한 거부는 `cancelled`, OS 드롭 통보는 `dropped`다. 마지막 값으로 대상의 수신·업로드 성공을 판단하지 않는다.
- 드래그가 끝나기 전에 응답 또는 이벤트가 먼저 올 수 있다. 같은 시도는 한 번만 종료하고 이전 응답은 최신 스냅샷을 덮지 않는다.
