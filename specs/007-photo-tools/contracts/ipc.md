# 007 · 카드 명령 계약

두 명령 모두 로컬 `card`만 사용한다. [자료 제약](../data-model.md)에 없는 필드는 거부한다. 경로·URL·파일 바이트·사용자가 정한 결과 크기를 받지 않는다.

| 명령 | 본문 | 응답 |
| --- | --- | --- |
| `compose_photo` | `Draft`를 직접 전달 | 성공 시 빈 값. 상태 갱신 후 결과의 축소본을 받는다. |
| `restore_photos` | `jobId`, `revision`, `confirmReveal: true` | 성공 시 빈 값. 현재 세대가 결과인 경우만 처리한다. |

```json
{
  "jobId": "j7",
  "revision": 1,
  "layout": "single",
  "photoIds": ["p7"],
  "marks": [{"kind":"mask","x1":12,"y1":20,"x2":58,"y2":34}]
}
```

기존 `state-changed`와 `get_snapshot`을 사용한다. `Job.result`만 선택적으로 추가한다. 결과는 현재 사진 한 장이므로 기존 `read_thumbnail`, `copy_photo`, `start_drag` 계약을 사용한다. 원본 사진의 ID, 다른 버전의 결과, 합치기 순서 위조를 거부한다. `COMPOSITION_TOO_LARGE`는 크기·처리량 제한, 나머지 오류는 기존 코드로 표현한다.
