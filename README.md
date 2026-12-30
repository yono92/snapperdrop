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

## Windows에서 사용하기

작업 표시줄에서 SnapperDrop 아이콘을 클릭하면 캡처와 설정 메뉴가 열립니다.

| 동작 | 방법 |
| --- | --- |
| 새 작업 시작 | `Ctrl + Shift + F9` 또는 트레이의 ‘새 캡처’에서 영역, 창, 전체 화면 중 선택 |
| 선택 취소 | `Esc` 또는 마우스 오른쪽 버튼 |
| 여러 장 모으기 | ‘한 장 더’로 첫 사진을 포함해 최대 5장까지 촬영 |
| 한 장 또는 묶음 옮기기 | 사진을 끌면 해당 사진 한 장, ‘3장 모두 끌기’처럼 장수가 표시된 등껍질을 끌면 묶음 전체 전달 |
| 이전 작업 찾기 | `Ctrl + Shift + F10` 또는 트레이의 ‘최근 캡처’로 카드를 열고 시계 아이콘 선택 |
| 사진 복사 | 사진 아래의 ‘복사’를 눌러 보이는 원본 또는 결과 한 장을 클립보드에 기록 |
| 표시와 가리기 | ‘편집’에서 ‘화살표’나 ‘가리기’로 영역을 지정한 뒤 ‘편집 적용’ 선택 |
| 여러 장 합치기 | 2~5장을 모아 ‘편집 및 합치기’에서 방향을 고른 뒤 ‘세로로 합치기’ 또는 ‘가로로 합치기’ 선택 |
| 원본 다시 보기 | ‘원본으로 되돌리기’를 누르고 가린 내용도 다시 보인다는 안내 확인 |
| 앱 종료 | 트레이에서 ‘종료’ 선택 |

Windows 기본 캡처 단축키는 그대로 둡니다. 키가 겹치면 트레이의 ‘설정’에서 촬영은 `Ctrl + Shift + F7`, 최근 열기는 `Ctrl + Shift + F8` 등록을 시도할 수 있습니다.

### 편집한 사진만 전달하려면

편집 화면에서 드래그하거나 시작점과 끝점을 차례로 누르세요. 키보드로는 방향키로 이동한 뒤 `Enter`로 두 점을 정합니다. `Esc`는 그리고 있는 표시를 취소합니다. 편집을 적용하거나 여러 장을 합치면 카드에 결과 PNG 한 장만 남습니다. 가린 영역과 합친 순서를 확인한 뒤 끌거나 복사하세요.

‘원본으로 되돌리기’를 누르면 편집 전 묶음을 다시 볼 수 있습니다. 가리기를 해도 원본과 이미 다른 곳으로 보낸 사본은 지워지지 않습니다. [사진 도구의 검증 현황](specs/007-photo-tools/results.md)

### 사진은 어디에 남나요?

- 조작이 없으면 카드는 6초 뒤 접힙니다. ‘닫기’도 카드만 숨깁니다. 앱은 계속 실행됩니다.
- 최근 작업은 마지막 촬영부터 10분 동안 최대 5개까지 보관합니다. ‘기록 삭제’는 선택한 작업만, 앱 종료는 최근 목록 전체를 비웁니다.
- 다른 앱이 뒤늦게 파일을 읽을 수 있도록 전달용 PNG는 마지막 드롭 후 15분 동안 보호합니다. 직접 폴더에 저장한 파일은 앱에서 지우지 않습니다.
- SnapperDrop은 클립보드를 감시하지 않습니다. 웹사이트는 파일을 놓는 즉시 업로드할 수 있으니 첨부할 곳을 먼저 확인하세요. [임시 파일과 개인정보 처리](docs/PRIVACY.md)

## Windows에서 빌드하기

다운로드로 제공하는 **Rust + Iced 시험판**은 Windows x64에서 다음 명령으로 빌드합니다. [캡처 모드](specs/008-capture-modes/quickstart.md) · [카드](specs/009-capture-card/results.md) · [트레이](specs/010-tray-menu/results.md)

```powershell
cargo build --manifest-path src-tauri/Cargo.toml --release --locked --no-default-features --features shell-iced
```

### Tauri 기본판과 설치 후보

[검증 현황](docs/VERIFICATION.md) · [배포 절차](docs/RELEASE.md) · [설치 시험 결과](specs/004-desktop-release/results.md) · [사진과 개인정보](docs/PRIVACY.md)

Windows 11 x64에 Node.js 24와 npm, Rust 1.94 이상 MSVC 안정판과 Clippy, C++ 데스크톱 빌드 도구, Windows SDK, WebView2 Runtime, Edge를 준비합니다. [빌드 환경 안내](docs/RELEASE.md)와 [Tauri 개발 준비](https://v2.tauri.app/start/prerequisites/)를 참고하세요.

프로젝트 루트에서 PowerShell을 열고 개발 도구를 확인합니다. 첫 빌드에는 의존성과 설치 도구를 받기 위한 인터넷 연결이 필요합니다.

```powershell
npm.cmd run doctor
npm.cmd run verify
```

진단 결과에 표시된 필수 도구를 준비한 뒤 목적에 맞는 명령을 하나 실행합니다.

| 목적 | `package-lock.json`과 `src-tauri/Cargo.lock`이 모두 있을 때 | 하나라도 없을 때 |
| --- | --- | --- |
| 자동 검사만 실행 | `npm.cmd run package:windows -- --checks-only` | `npm.cmd run package:windows -- --prepare-locks --checks-only` |
| 검사 후 설치 파일 생성 | `npm.cmd run package:windows` | `npm.cmd run package:windows -- --prepare-locks` |

`--prepare-locks`는 없는 잠금 파일만 생성합니다. 첫 빌드 후 두 파일을 검토하고 소스와 함께 버전 관리합니다.

빌드에 성공하면 `artifacts/windows-0.1.0-<UTC 시각>/`에 **`SnapperDrop_0.1.0_x64-setup.exe`**가 생깁니다. 같은 폴더에 해시(`SHA256SUMS.txt`), 빌드 정보(`candidate.json`), 아직 작성하지 않은 실기기 시험표(`acceptance.json`)도 저장됩니다. [서명·설치·제거 검증](docs/RELEASE.md)을 마치기 전에는 내부 시험용으로만 사용하세요.

### 개발과 시험

두 잠금 파일을 준비했다면 아래 명령으로 의존성을 설치하고 데스크톱 앱을 개발 모드로 실행합니다. `npm.cmd run dev`는 웹 화면용 서버만 엽니다.

```powershell
npm.cmd ci
npm.cmd run tauri -- dev
```

필요한 검사만 개별적으로 실행할 수도 있습니다.

```powershell
npm.cmd run check
npm.cmd test
npm.cmd run test:dom
$env:SNAPPER_BROWSER = 'msedge'
npm.cmd run test:ui
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

- **화면 미리보기**는 `npm.cmd run preview:ui`로 생성한 `artifacts/SnapperDrop-0.1.0-UI.html`에서 확인합니다. 모의 데이터만 사용하므로 실제 촬영·드래그·클립보드 동작을 검증하려면 데스크톱 앱을 실행하세요.
- **합성 사진 시험**은 실행 중인 앱을 종료한 뒤 `npm.cmd run tauri -- dev -- -- --fixtures=3`으로 시작합니다. 디버그 빌드에서만 1~5장을 지정할 수 있습니다.
- **실제 수신 시험**은 프로젝트의 [합성 PNG 수신 검사](tests/receiver/index.html)와 [영역 픽셀 검사](tests/region/index.html) 파일을 로컬 브라우저에서 직접 열어 진행합니다.

실행 파일은 `--capture`로 영역 캡처를 시작하고 `--recent`로 최근 작업을 엽니다. macOS에서는 Ctrl 대신 Command를 사용합니다. Linux 실행기에는 두 동작이 모두 있으며, Wayland에서는 시스템에서 지정한 단축키와 취소 동작을 따릅니다.

## 프로젝트 구조

| 위치 | 내용 |
| --- | --- |
| `src/` | Svelte 5 카드·선택 창·최근 목록, TypeScript 상태 및 IPC |
| `src-tauri/` | Rust 도메인, 캡처·파일 보관·드래그·플랫폼 어댑터, Tauri 2 권한·패키징 |
| `assets/`, `tests/` | [Snapper 로고 원본](assets/snapper.svg), 합성 시료와 수신·화면·배포 검사 |
| `scripts/` | 환경 진단, 명령과 권한 대조, Windows 설치 후보 생성·검증 |
| `docs/`, `specs/` | 기획·설계와 기능별 명세, 구현 계획, 작업 목록, 검증 기록 |
| `.specify/`, `.agents/skills/` | GitHub Spec Kit 1.5.1 설정과 Codex 스킬 |

`assets/snapper.svg`를 수정한 뒤 `npm.cmd run icons`를 실행하면 `src-tauri/icons/`에 플랫폼별 앱 아이콘과 트레이 아이콘을 다시 만듭니다.

## 설계와 Spec Kit

[기획서](docs/PRD.md) · [기술 설계](docs/ARCHITECTURE.md) · [공통 원칙](.specify/memory/constitution.md) · [작업 지침](AGENTS.md)

| 기능 | 명세 | 작업 | 검증 |
| --- | --- | --- | --- |
| 001 | [네이티브 파일 드래그](specs/001-native-file-drag/spec.md) | [작업](specs/001-native-file-drag/tasks.md) | [절차](specs/001-native-file-drag/quickstart.md) · [결과](specs/001-native-file-drag/results.md) |
| 002 | [영역 캡처](specs/002-region-capture/spec.md) | [작업](specs/002-region-capture/tasks.md) | [절차](specs/002-region-capture/quickstart.md) · [결과](specs/002-region-capture/results.md) |
| 003 | [카드와 최근 작업](specs/003-card-history/spec.md) | [작업](specs/003-card-history/tasks.md) | [절차](specs/003-card-history/quickstart.md) · [결과](specs/003-card-history/results.md) |
| 004 | [실행과 배포](specs/004-desktop-release/spec.md) | [작업](specs/004-desktop-release/tasks.md) | [절차](specs/004-desktop-release/quickstart.md) · [결과](specs/004-desktop-release/results.md) |
| 005 | [자동 업데이트](specs/005-auto-update/spec.md) | [계획](specs/005-auto-update/plan.md) · [작업](specs/005-auto-update/tasks.md) | [절차](specs/005-auto-update/quickstart.md) · [결과](specs/005-auto-update/results.md) |
| 006 | [Iced 전환 검토](specs/006-iced-migration/spec.md) | [계획](specs/006-iced-migration/plan.md) · [작업](specs/006-iced-migration/tasks.md) | [절차](specs/006-iced-migration/quickstart.md) · [결과](specs/006-iced-migration/results.md) |
| 007 | [사진 편집과 합치기](specs/007-photo-tools/spec.md) | [계획](specs/007-photo-tools/plan.md) · [작업](specs/007-photo-tools/tasks.md) | [절차](specs/007-photo-tools/quickstart.md) · [결과](specs/007-photo-tools/results.md) |
| 008 | [영역·창·전체 화면](specs/008-capture-modes/spec.md) | [계획](specs/008-capture-modes/plan.md) · [작업](specs/008-capture-modes/tasks.md) | [절차](specs/008-capture-modes/quickstart.md) · [결과](specs/008-capture-modes/results.md) |
| 009 | [사진 중심의 캡처 카드](specs/009-capture-card/spec.md) | [계획](specs/009-capture-card/plan.md) · [작업](specs/009-capture-card/tasks.md) | [입력](specs/009-capture-card/contracts/card.md) · [결과](specs/009-capture-card/results.md) |
| 010 | [Windows 트레이 메뉴](specs/010-tray-menu/spec.md) | [계획](specs/010-tray-menu/plan.md) · [작업](specs/010-tray-menu/tasks.md) | [입력](specs/010-tray-menu/contracts/menu.md) · [결과](specs/010-tray-menu/results.md) |

005의 화면은 미리보기에서 **업데이트 체험**을 선택하면 확인할 수 있습니다. 실제 설치는 하지 않습니다. 승인된 채널을 포함한 Windows x64 NSIS 설치본에서는 트레이 또는 실행 설정에서 버전을 확인합니다. 자동 확인은 선택 사항이며 24시간마다 확인합니다. 다운로드와 재시작을 각각 승인해야 합니다. 최근 목록이 비워지므로 필요한 사진을 먼저 저장하세요. [오류 복구 안내](docs/RECOVERY.md)와 [담당자용 검증 절차](docs/RELEASE.md)를 구분해 두었습니다.

[Windows용 Rust + Iced 시험판](specs/008-capture-modes/quickstart.md)에서 Ctrl+Shift+F9를 누르면 화면 위에 캡처 도구가 나타납니다. 바로 드래그하거나 ‘창’ 또는 ‘전체 화면’을 선택하세요. Ctrl+Shift+F10을 누르면 최근 캡처를 다시 볼 수 있습니다.

| 모드 | 사용 방법 |
| --- | --- |
| 영역 · 1 | 바로 드래그합니다. 도구 모음이 가리면 Tab으로 숨깁니다. |
| 창 · 2 | 강조된 창을 클릭합니다. 다른 창 뒤에 가려진 내용도 담길 수 있습니다. |
| 전체 화면 · 3 | 캡처할 화면을 클릭합니다. 모니터가 여러 대라면 클릭한 화면만 캡처합니다. |

취소하려면 Esc나 ×를 누르거나 마우스 오른쪽 버튼을 클릭하세요. ‘한 장 더’를 누르면 다시 영역을 선택할 수 있습니다. 다른 방식으로 캡처한 이미지도 최대 5장까지 모아 [편집하거나 한 장으로 합칠 수 있습니다](specs/006-iced-migration/quickstart.md#windows에서-직접-캡처하고-편집하기).

[009 카드](specs/009-capture-card/spec.md)는 Windows의 밝은 테마와 어두운 테마를 따릅니다. 사진을 바로 끌거나 아래의 ‘복사’, ‘편집’, ‘한 장 더’를 누르세요. 오른쪽 위 시계는 최근 캡처를 열고, ‘⋯’에는 새 캡처와 설정, 기록 삭제가 있습니다. 두 장부터는 사진 한 장과 ‘모두 끌기’ 손잡이를 구분해 사용하세요.

[010 트레이 메뉴](specs/010-tray-menu/spec.md)는 작업 표시줄의 SnapperDrop 아이콘을 우클릭하거나 좌클릭하면 열립니다. 새 캡처와 최근 캡처 옆에는 실제 등록된 단축키가 표시됩니다. 방향키와 Enter로도 항목을 선택할 수 있고, Esc를 누르거나 메뉴 바깥을 클릭하면 메뉴만 닫힙니다.

현재 기본판은 Tauri + Svelte입니다. Iced 시험판의 [실기기 결과](specs/006-iced-migration/results.md)와 [이전 범위](specs/006-iced-migration/plan.md#기능별-이전-범위)를 구분합니다. Windows 외부 파일 수신과 macOS·Linux 대응, [성능 비교](specs/006-iced-migration/contracts/benchmark.md), Windows 설치·갱신 검증을 마친 뒤 전환 여부를 결정합니다.

이 저장소에는 Spec Kit이 이미 설정되어 있습니다. Python 3.11 이상에서 다음 명령으로 008의 명세와 작업 목록을 확인할 수 있습니다. 새 PowerShell 창에서 실행하면 다른 세션의 활성 기능을 바꾸지 않습니다. `py` 명령이 없다면 설치된 Python 버전을 확인하고 `py -3` 대신 `python`을 사용하세요.

```powershell
$env:SPECIFY_FEATURE_DIRECTORY = 'specs/008-capture-modes'
$env:SPECIFY_FEATURE_NO_PERSIST = '1'
py -3 .specify/scripts/python/check_prerequisites.py --json --require-spec --require-tasks --include-tasks
```

005 또는 006을 확인할 때는 첫 줄의 경로를 각각 `specs/005-auto-update`, `specs/006-iced-migration`으로 바꿉니다. `.specify/feature.json`은 각 작업 환경에서만 관리합니다.

새 기능은 `$speckit-specify` → `$speckit-plan` → `$speckit-tasks` → `$speckit-analyze` → `$speckit-implement` → `$speckit-converge` 순서로 관리합니다. [GitHub Spec Kit](https://github.com/github/spec-kit/releases/tag/v1.5.1)의 템플릿·스크립트·스킬에는 [동봉된 MIT 라이선스](SPEC-KIT-LICENSE.txt)가 적용됩니다.
