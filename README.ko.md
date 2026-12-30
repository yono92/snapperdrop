# SnapperDrop

[English](README.md) · **한국어**

<img src="assets/snapper.svg" width="96" height="96" alt="거북이 마스코트 Snapper" align="right">

**찍고, 끌어다 놓으면 끝.** 원하는 영역이나 창, 모니터 한 대를 캡처하고 폴더나 웹페이지 첨부 영역에 놓으세요. 최대 다섯 장을 한꺼번에 PNG로 옮길 수 있습니다.

**[Windows 11 x64용 ZIP 다운로드](https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.2/SnapperDrop-Windows-x64.zip)**

[미리보기 2 변경 사항과 SHA-256](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.2) · [모든 버전](https://github.com/yono92/snapperdrop/releases)

## 처음 사용하기

1. ZIP의 압축을 풀고 **SnapperDrop.exe**를 실행하세요. 설치는 필요 없습니다.
2. **Ctrl + Shift + F9**를 누르고 원하는 영역을 드래그하세요. 창은 **2**, 모니터 한 대는 **3**을 누르고 대상을 클릭하세요.
3. 카드의 사진을 폴더나 첨부 영역에 끌어다 놓고 파일이 들어갔는지 확인하세요.

<p align="center">
  <img src="assets/card-ko.png" alt="한 장 더, 복사, 편집 버튼이 있는 캡처 카드" width="360">
  &nbsp;
  <img src="assets/settings-ko.png" alt="언어와 단축키 설정" width="360">
</p>

## 사용법

| 할 일 | 기본 조작 |
| --- | --- |
| 새 캡처 | 다른 앱을 쓰는 중에도 Ctrl + Shift + F9 |
| 캡처 방식 선택 | 1 영역 · 2 창 · 3 전체 화면 · Esc 취소 |
| 가장 최근 캡처 열기 | 다른 앱을 쓰는 중에도 Ctrl + Shift + F10 |
| 마지막 사진 복사 | 기본 카드가 활성화된 상태에서 Ctrl + C |
| 특정 사진 복사 | 해당 사진 아래의 **복사** |
| 여러 장 옮기기 | **한 장 더**로 모은 후 **모두 끌기**를 드래그 |
| 가리기, 화살표, 합치기 | **편집** 또는 **편집 및 합치기**에서 작업 후 적용 |
| 최근 목록 열기와 전체 삭제 | 시계 아이콘 또는 R을 누르고 **모두 지우기**로 전체 삭제 |
| 앱 종료 | 작업 표시줄의 트레이 아이콘을 클릭하고 **종료** 선택 |

### 언어와 단축키 변경

카드의 **… → 설정** 또는 트레이의 **설정**을 여세요. **시스템**은 Windows 표시 언어가 한국어일 때 한국어로, 그 외에는 영어로 표시합니다. **한국어**나 **English**를 선택하면 즉시 바뀝니다.

변경할 단축키를 클릭한 뒤 새 조합을 누르세요. **Esc**는 취소, **기본값**은 해당 키만 초기화합니다. **!** 표시는 Windows에 등록되지 않은 키입니다. 새 키가 충돌하면 기존에 등록된 키를 유지합니다.

- 전역 단축키는 Ctrl + Shift, Alt + Shift, Ctrl + Alt 또는 세 키 모두에 영문자나 숫자를 조합하세요.
- 카드 복사는 Ctrl 또는 Alt 한 개만 영문자나 숫자에 조합해도 됩니다.
- 세 동작 모두 Ctrl 또는 Alt와 F1~F11을 조합할 수 있습니다. Alt + F4는 제외합니다.

설정은 `%LOCALAPPDATA%\SnapperDrop\settings.json`에 저장됩니다. [문제 해결](docs/RECOVERY.md)

## 보관과 공유

최근 작업은 최대 5개까지 각 묶음의 마지막 촬영부터 10분간 보관됩니다. ×는 카드만 닫습니다. 앱을 종료하면 목록이 비워집니다.

가리기를 적용해도 원본은 보관 기간 동안 남습니다. PNG는 암호화하지 않은 임시 파일입니다. 전달한 파일은 수신 앱이 뒤늦게 열 수 있어 드롭 후 최소 15분간 보관합니다. 일부 사이트는 드롭 즉시 업로드하므로 결과를 먼저 확인하세요. [사진과 임시 파일 관리](docs/PRIVACY.md)

## 배포 상태

코드 서명이 없어 Windows에서 경고가 표시될 수 있습니다. 자동 업데이트는 지원하지 않습니다. 필요한 사진을 저장하고 트레이에서 기존 앱을 종료한 뒤 새 폴더에 압축을 푸세요. 현재 실행 파일은 Windows 11 x64용입니다. macOS와 Linux는 아직 배포하지 않습니다.

[빌드와 테스트](docs/DEVELOPMENT.md) · [검증 기록](docs/VERIFICATION.md) · [문제 신고](https://github.com/yono92/snapperdrop/issues)
