# 007 · 사진 편집 검증 기록

[시험 절차](quickstart.md) · [작업 목록](tasks.md) · [전체 검증 현황](../../docs/VERIFICATION.md)

2026-12-30 기준으로 T001~T016의 구현과 문서화를 마쳤다. T017과 T018은 열어 둔다. Windows 11 x64에서 독립적인 Node 시험을 수행했다. Rust 컴파일과 실제 설치본의 캡처·클립보드·파일 전달은 미시험이다.

| 기준 | 자동·모의 검증 | 설치본 실측 |
| --- | --- | --- |
| SC-001 | 1,140 × 760 합성 사진의 866,400픽셀 전체를 가림 안팎으로 나눠 대조했다. 별도 수신기에서 정방향·역방향·겹침·양 끝 5건과 가림 안팎 각 1픽셀 손상 거부를 확인했다. | 미시험 |
| SC-002 | 두 점 클릭, 포인터 중단, 키보드 입력, 실행 취소·다시 실행, 대상 변경 취소, 편집 취소와 복귀를 메모리 DOM에서 확인했다. 실제 작은 창과 포커스는 브라우저 검사가 남았다. | 미시험 |
| SC-003 | 서로 다른 크기의 2·3·5장을 가로·세로로 합친 6건의 출력 크기·순서·흰 여백을 대조했다. 수신기에서도 6건의 PNG와 1픽셀 여백 손상 거부를 확인했다. | 미시험 |
| SC-004 | 결과 한 장의 복사·드래그 요청, 복귀 안내 취소와 다시 확인, 원본 재선택을 모의 명령으로 대조했다. | 미시험 |
| SC-005 | 모의 시계에서 898,999ms까지 파일 읽기 0회, 899,000ms에 최초 1회를 확인했다. 중간에 화면 옵션을 바꿔도 기존 판정 기준을 유지했다. 900,000ms까지 지연된 회차는 읽기 없이 재시험으로 분류했다. 두 세대 파일의 실제 보관 검증이 남았다. | 미시험 |
| SC-006 | 크기 한도·저장 실패 뒤 재시도와 수신기 배율·순번 오류를 확인했다. 만료·중복·다른 작업·순서 위조 거부의 Rust 시험은 작성 후 실행 대기 중이다. | 미시험 |

## 검증 방법

- [좌표와 이력](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src/lib/editor/geometry.test.ts), [카드 조작](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/ui/dom.mjs), [파일 수신](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/receiver/receiver.test.js)을 실행했다. 표의 픽셀 비교는 실제 PNG를 인코딩·디코딩한 결과다. 입력은 합성 시료이며 앱의 Rust 렌더러 대신 [미리보기용 Canvas](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/ui/composition-mock.ts)를 사용했다.
- [수신 기준](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/receiver/reference.js)은 받은 PNG의 크기와 앱의 배치 함수를 사용하지 않는다. 알려진 패턴과 시험자가 선택한 배율·장수·입력 순서로 대조할 픽셀을 계산한다. sRGB 연산이나 HDR 설정으로 차이가 생기면 실제 수치와 환경을 적고 통과로 집계하지 않는다.
- [Rust 도메인](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/domain/composition/tests.rs), [저장소](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/storage/composition/tests.rs)와 [이력](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/src-tauri/src/domain/tests.rs)의 시험은 Rust 도구가 없어 미실행이다. [Playwright](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/ui/browser.mjs)는 브라우저 실행 권한 오류로 미실행이다. 배포용 [실측표](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/scripts/acceptance.mjs)의 여섯 행은 직접 확인해야 한다.

## 실기기 수신

| 환경 | 빌드·버전·해시·배율 | 결과 복사·드롭 | 원본 복귀·드롭 | 원본·결과 899초 첫 읽기 | 보관·실패 복구 |
| --- | --- | --- | --- | --- | --- |
| Windows 11 x64 | 미시험 | 미시험 | 미시험 | 미시험 | 미시험 |
| macOS | 미시험 | 미시험 | 미시험 | 미시험 | 미시험 |
| Linux X11 | 미시험 | 미시험 | 미시험 | 미시험 | 미시험 |
| Wayland GNOME | 미시험 | 미시험 | 미시험 | 미시험 | 미시험 |
| Wayland KDE Plasma | 미시험 | 미시험 | 미시험 | 미시험 | 미시험 |

실측 시 후보 SHA-256, 화면과 수신 앱 버전, 각 회차의 성공·실패 수, 실제 최초 읽기 시간, 픽셀 차이와 복구 결과를 기록한다. 원본에 실제 개인정보를 쓰지 않는다.
