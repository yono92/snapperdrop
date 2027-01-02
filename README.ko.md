<p align="center">
  <a href="README.md">English</a> &nbsp;·&nbsp; <b>한국어</b>
</p>

<h1 align="center">
  <img src="assets/banner.svg" alt="SnapperDrop" width="100%">
</h1>

<p align="center">
  <strong>캡처한 사진을 폴더나 웹페이지에 바로 끌어다 놓으세요.</strong><br>
  영역, 창, 모니터 한 대를 캡처하고 최대 5장까지 PNG로 한 번에 옮길 수 있어요.
</p>

<p align="center">
  <a href="https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Windows-x64.zip"><img src="assets/download-ko.svg" width="332" alt="Windows 11 x64용 미리보기 7 다운로드 (ZIP)"></a>
</p>

<p align="center">
  <a href="https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Linux-x64.zip">Linux x64 ZIP (실험판)</a> &nbsp;·&nbsp;
  <a href="docs/GUIDE.md#linux-x64">Linux 실행 방법</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.7">미리보기 7 · SHA-256</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/releases">모든 버전</a> &nbsp;·&nbsp;
  <a href="docs/PRIVACY.md#한국어">개인정보 처리방침</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/issues/new/choose">문제 신고</a>
</p>

<p align="center">
  <img src="assets/card-ko.png" width="348" alt="캡처 카드에서 사진 한 장을 끌거나 복사, 편집, 캡처 추가를 선택할 수 있습니다">
  &nbsp;
  <img src="assets/group-ko.png" width="348" alt="세 장을 한꺼번에 옮기는 모두 끌기 손잡이">
</p>

## Windows에서 처음 사용하기

1. ZIP을 풀고 **SnapperDrop.exe**를 실행하세요. 설치는 필요 없습니다.
2. <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F9</kbd>를 누르고 원하는 영역을 드래그하세요. 창은 <kbd>2</kbd>, 모니터 한 대는 <kbd>3</kbd>을 누르고 대상을 클릭하세요.
3. 카드의 사진을 폴더나 파일 첨부 영역에 끌어다 놓으세요. 여러 장을 옮기려면 **＋ 캡처 추가**로 사진을 모은 뒤 **모두 끌기** 손잡이를 드래그하세요.

## Windows 사용법

| 할 일 | 기본 조작 |
| --- | --- |
| 새 캡처 | 다른 앱을 쓰는 중에도 Ctrl + Shift + F9 |
| 캡처 방식 선택 | 1 영역 · 2 창 · 3 전체 화면 · Esc 취소 |
| 가장 최근 캡처 열기 | 다른 앱을 쓰는 중에도 Ctrl + Shift + F10 |
| 마지막 사진 복사 | 기본 카드가 활성화된 상태에서 Ctrl + C |
| 특정 사진 복사 | 해당 사진 아래의 **복사** |
| 여러 장 옮기기 | **＋ 캡처 추가**로 현재 묶음에 추가한 뒤 **모두 끌기**를 드래그 |
| 가리기, 화살표, 합치기 | **편집** 또는 **편집 및 합치기**에서 작업 후 적용 |
| 최근 목록 열기와 전체 삭제 | 시계 아이콘 또는 R을 누르고 **모두 지우기**로 전체 삭제 |
| 앱 종료 | 작업 표시줄의 트레이 아이콘을 클릭하고 **종료** 선택 |

### 언어와 단축키 변경

카드의 **톱니바퀴**를 누르거나 트레이에서 **설정**을 선택하세요. 접힌 카드에서도 톱니바퀴를 쓸 수 있습니다. 카드가 안 보이면 **Ctrl + Shift + F10**으로 다시 여세요. **시스템**은 Windows 표시 언어가 한국어일 때 한국어로, 그 외에는 영어로 표시합니다. **한국어**나 **English**를 선택하면 즉시 바뀝니다.

변경할 단축키를 클릭한 뒤 새 조합을 누르세요. **Esc**는 취소, **기본값**은 해당 키만 초기화합니다. **!** 표시는 Windows에 등록되지 않은 키입니다. 새 키가 충돌하면 기존에 등록된 키를 유지합니다.

- 전역 단축키는 Ctrl + Shift, Alt + Shift, Ctrl + Alt 또는 세 키 모두에 영문자나 숫자를 조합하세요.
- 카드 복사는 Ctrl 또는 Alt 한 개만 영문자나 숫자에 조합해도 됩니다.
- 세 동작 모두 Ctrl 또는 Alt와 F1~F11을 조합할 수 있습니다. Alt + F4는 제외합니다.

설정은 `%LOCALAPPDATA%\SnapperDrop\settings.json`에 저장됩니다. [문제 해결](docs/RECOVERY.md)

<details>
<summary>언어와 단축키 설정 화면 보기</summary>
<p align="center"><img src="assets/settings-ko.png" width="360" alt="한국어 설정 화면"></p>
</details>

### Windows 통합

카드의 톱니바퀴 또는 트레이에서 **설정 → Windows 통합**을 여세요. 두 기능 모두 직접 켤 때만 등록합니다.

- **Print Screen으로 새 캡처**를 켜면 기존 키도 계속 쓸 수 있습니다. 다른 앱에서 Print Screen을 눌러 보세요. Windows 캡처 도구가 열리면 **Windows 키보드 설정 열기**에서 해당 옵션을 직접 끈 뒤 돌아와 **다시 시도**를 선택하세요.
- **Windows 로그인 시 실행**을 켜면 기본적으로 트레이에서 시작합니다. 카드로 시작하려면 **트레이** 버튼을 누르세요. **시작 앱 설정 열기**에서 Windows가 실행을 허용하는지 확인하세요.
- 폴더를 옮기거나 지우기 전에는 자동 실행을 꺼 주세요. 기존 경로가 남았다면 Win + R에서 `shell:startup`을 열고 대상과 인자를 확인하세요. [복구 안내](docs/RECOVERY.md)

![Windows 통합 설정](assets/windows-ko.png)

### 캡처 도구

**… → 캡처 도구**에서 마지막 사진을 고정하거나 겹치는 사진을 이어 붙일 수 있습니다. Tesseract를 설치하면 사진의 글자를 복사할 수 있습니다. Windows와 Linux X11에서는 5초 GIF 녹화와 6초 스크롤 캡처도 지원합니다. [사용법과 OCR 설치 경로](docs/GUIDE.md#캡처-도구)

원본 자동 보관은 기본으로 꺼져 있습니다. 켜면 편집 전 PNG가 저장됩니다. GIF는 항상 저장됩니다. 최근 기록을 지워도 두 파일은 남으므로 보관 폴더에서 직접 삭제하세요.

### 1.0.0 출시 후보

[출시 전 확인 사항](specs/023-stable-release/spec.md) · 상단 다운로드는 기존 미리보기 7입니다.

사진 편집에서 **Tab**과 **Shift + Tab**으로 도구를 찾아 **Enter**로 선택하세요. 방향키로 이동하고 **Enter**로 시작점과 끝점을 정할 수 있습니다. 영상 편집기에서 **탐색**, **시작**, **끝**을 선택한 뒤 좌우 방향키로 0.1초씩 조절하세요. **Shift**를 누르면 1초씩 이동합니다. **Enter**를 누르면 탐색 위치의 미리보기를 새로 고칩니다.

[녹화 사용법](docs/RECORDING.md#한국어) · [도움말과 문제 해결](docs/SUPPORT.md#한국어) · [운영체제별 검증](specs/020-production-readiness/results.md) · [출시 전 검사](specs/022-release-verification/results.md) · [FFmpeg 제공 방식](docs/FFMPEG.md#한국어)

기본 카드에서 **F1**을 누르면 첫 안내를 다시 보거나 임시 파일 정리와 진단 보고서 저장을 할 수 있습니다. FFmpeg를 설치하면 MP4와 WebM으로 녹화하고 영상 카드를 끌어다 놓을 수 있습니다. MP4는 소프트웨어 인코딩이 기본이며 녹화 전 하드웨어 가속을 시험할 수 있습니다. Linux X11은 선택한 창의 단축키 표시를, Wayland는 포털로 공유한 모니터의 가장자리 자르기를 지원합니다. 공개 미리보기 7 ZIP과 기존 Store 제출본에는 이 기능이 없습니다.

### 로컬 MCP 연동

**설정 → AI 연동 (MCP)**에서 AI 앱을 연결할 수 있습니다. 새 캡처 또는 최근 묶음을 미리 보고 요청마다 한 번만 전송합니다. 기본으로 꺼져 있습니다. [연결 방법](docs/MCP.md#한국어)

## 보관과 공유

최근 작업은 최대 5개까지 각 묶음의 마지막 촬영부터 10분간 보관됩니다. ×는 카드만 닫습니다. 앱을 종료하면 목록이 비워집니다.

가리기를 적용해도 원본은 보관 기간 동안 남습니다. PNG는 암호화하지 않은 임시 파일입니다. 전달한 파일은 수신 앱이 뒤늦게 열 수 있어 드롭 후 최소 15분간 보관합니다. 일부 사이트는 드롭 즉시 업로드하므로 결과를 먼저 확인하세요. [사진과 임시 파일 관리](docs/PRIVACY.md#한국어)

## 배포 상태

[Linux x64 실험판](docs/GUIDE.md#linux-x64)은 X11에서 카드의 새 캡처를 눌러 영역, 창 또는 모니터 한 대를 선택할 수 있습니다. Wayland에서는 호환되는 데스크톱 포털이 필요하며, 전체 화면을 선택할 때 여러 모니터가 한꺼번에 찍힐 수 있습니다. macOS는 아직 개발 빌드만 있습니다.

Windows 11 x64 ZIP 버전은 기본적으로 하루 한 번 GitHub에서 새 버전을 확인합니다. 설정에서 **매일 자동 확인**을 끄거나 **업데이트 확인**을 직접 누를 수 있습니다. 트레이 메뉴에 **새 버전**이 표시되면 설정에서 **업데이트 받기**를 누르세요. 필요한 캡처를 저장하고 **설치 후 재시작**을 선택하세요. 언어와 단축키는 유지되고 최근 목록은 비워집니다.

미리보기 3까지는 한 번 직접 교체해야 합니다. 필요한 캡처를 저장하고 트레이에서 종료한 다음 쓰기 가능한 새 폴더에 압축을 푸세요. **SnapperDrop.exe** 이름을 유지하세요. 앱은 업데이트 안내의 전자서명과 파일을 검증합니다. 실행 파일에 Windows 게시자 서명이 없어 첫 실행 시 경고가 표시될 수 있습니다. [업데이트와 복구](docs/UPDATES.md#한국어)

[빌드와 테스트](docs/DEVELOPMENT.md) · [검증 기록](docs/VERIFICATION.md) · [문제 신고](https://github.com/yono92/snapperdrop/issues)
