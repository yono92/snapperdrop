# 001 · 기술 선택 근거

| 결정 | 이유와 대안 | 확인할 위험 |
| --- | --- | --- |
| Rust [drag](https://docs.rs/drag/latest/drag/enum.DragItem.html)의 Files + Copy | 여러 실제 파일을 한 번에 제공한다. 웹뷰에 파일 경로를 주는 플러그인은 중복이다. | 한글·공백 경로와 GTK 창, 드래그가 시작되는 시점 |
| [Tauri 앱 명령](https://v2.tauri.app/security/capabilities/)과 Rust 검증 | 임의 경로를 받지 않고 작업 ID로 파일을 결정한다. | 다른 창, 폐기된 작업, 중복 시도 |
| [TempDir](https://docs.rs/tempfile/latest/tempfile/struct.TempDir.html)와 별도 유예 | 드롭 시 즉시 삭제하면 늦게 읽는 앱에서 실패할 수 있다. | 15분은 검증용 초기값. 지연 읽기와 종료 후 정리 양쪽 확인 |
| 합성 사진 + 오프라인 수신 페이지 | 촬영 권한·네트워크 영향을 배제하고 파일 수신에 집중한다. | 수신 앱이 반환한 순서와 실제 파일명 순서를 나눠 확인 |

[라이브러리 변경 내역](https://github.com/crabnebula-dev/drag-rs/releases)에 맞춰 Linux에서 gtk 0.19 중복과 비ASCII 경로를 회귀 시험한다. 위 판단은 문서 검토 결과다.
