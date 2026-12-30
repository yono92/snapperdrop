# SnapperDrop

<img src="assets/snapper.svg" width="100" height="100" alt="민트색 원 안에 렌즈 모양 등껍질을 한 거북이 Snapper" align="right">

**찍고, 끌어다 놓으면 끝.** 영역, 창 또는 화면 한 대를 캡처하고 사진을 폴더나 웹페이지의 첨부 영역으로 드래그하세요. 최대 다섯 장을 한꺼번에 PNG로 옮길 수 있습니다.

## [⬇ Windows 11 x64용 다운로드 (ZIP)](https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.1/SnapperDrop-Windows-x64.zip)

**0.1.0 미리보기 1** · 설치 없이 실행 · [변경 사항과 SHA-256](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1) · [모든 버전](https://github.com/yono92/snapperdrop/releases)

1. ZIP의 압축을 풀고 **`SnapperDrop.exe`**를 실행하세요.
2. **`Ctrl + Shift + F9`**를 누른 뒤 원하는 영역을 드래그하세요.
3. 카드에 보이는 사진을 폴더나 첨부 영역에 끌어다 놓으세요.

> 이 Windows 시험판에는 코드 서명이 없어 보안 경고가 표시될 수 있습니다. 자동 업데이트는 지원하지 않습니다. 새 버전을 실행하기 전에 필요한 사진을 저장하고 트레이 메뉴에서 기존 앱을 종료하세요. macOS와 Linux용 다운로드는 아직 없습니다.

<p align="center">
  <img src="assets/windows-card.png" alt="한 장 더, 복사, 편집 버튼이 있는 캡처 카드" width="360">
  &nbsp;
  <img src="assets/windows-tray.png" alt="새 캡처, 최근 캡처, 설정, 종료가 있는 트레이 메뉴" width="276">
</p>

## 사용법

| 할 일 | 방법 |
| --- | --- |
| 새 캡처 | `Ctrl + Shift + F9`를 누르고 영역, 창, 전체 화면 중 선택 |
| 캡처 방식 변경 | `1` 영역 · `2` 창 · `3` 전체 화면 · `Esc` 취소 |
| 여러 장 옮기기 | ‘한 장 더’로 최대 5장까지 모은 뒤 ‘모두 끌기’를 드래그 |
| 편집하거나 합치기 | ‘편집’에서 가리기·화살표를 적용하거나 ‘편집 및 합치기’에서 방향 선택 |
| 최근 캡처 열기 | `Ctrl + Shift + F10`으로 카드를 열고 시계 아이콘 클릭 |
| 설정과 종료 | 작업 표시줄에서 SnapperDrop 아이콘 클릭 |

단축키가 다른 앱과 겹치면 트레이의 ‘설정’에서 대체 키를 등록하세요. 카드의 ×를 누르면 창만 닫히고 앱은 계속 실행됩니다.

### 캡처 보관과 공유

최근 작업은 마지막 촬영부터 최대 10분간 5개까지 보관하며 앱을 종료하면 목록이 비워집니다. 필요한 사진은 폴더에 끌어다 놓아 저장하세요.

사진을 가려도 편집 전 원본은 보관 기간 동안 남습니다. 웹사이트가 파일을 놓는 즉시 업로드할 수 있으니 공유 전에 결과를 확인하세요. [사진과 임시 파일 관리](docs/PRIVACY.md)

## 소스에서 실행

Windows에서 Rust와 Iced를 사용합니다. 프로젝트 루트에서 `cargo run --locked`로 실행하고 `cargo test --locked`로 검사하세요.

[빌드와 테스트](docs/DEVELOPMENT.md) · [문제 신고](https://github.com/yono92/snapperdrop/issues) · [릴리스 기록](https://github.com/yono92/snapperdrop/releases)
