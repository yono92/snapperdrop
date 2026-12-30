# SnapperDrop 개발 안내

[Windows 미리보기](../README.md)는 Rust와 Iced로 빌드합니다. Cargo의 기본 기능은 Tauri 2와 Svelte 5입니다. 두 방식은 같은 Rust 도메인과 PNG 저장소를 사용하며 빌드할 때 하나를 선택합니다.

## Windows 미리보기

Windows x64에서 Rust 1.94 이상을 준비하고 프로젝트 루트의 PowerShell에서 실행하세요. 처음 빌드할 때 Cargo가 의존성을 내려받습니다.

```powershell
cargo build --manifest-path src-tauri/Cargo.toml --release --locked --no-default-features --features shell-iced
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced
```

실행 파일은 `src-tauri/target/release/snapperdrop.exe`입니다. 기존 버전이 실행 중이면 요청이 그쪽으로 전달됩니다. 새 빌드를 시험하기 전에 필요한 캡처를 저장하고 기존 앱을 트레이에서 종료하세요.

```powershell
# 직접 촬영 없이 합성 사진 3장으로 드래그 시험
cargo run --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced -- --fixtures=3

# Windows 글꼴과 GPU를 사용하는 카드·트레이 렌더링 검사
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features card-preview --lib preview_ -- --ignored --test-threads=1
```

`--fixtures`는 디버그 빌드에서만 1~5장을 지원합니다. [실행 환경](../specs/006-iced-migration/quickstart.md) · [캡처 검증](../specs/008-capture-modes/quickstart.md) · [트레이 검증](../specs/010-tray-menu/results.md)

## Tauri 기본판

Windows 11 x64에서 Node.js 24, npm, Rust MSVC 1.94 이상과 Clippy, C++ 데스크톱 빌드 도구, Windows SDK, WebView2 Runtime, Edge를 준비하세요. [환경과 배포 절차](RELEASE.md)

```powershell
npm.cmd run doctor
npm.cmd ci
node scripts/verify-project.mjs --locked
npm.cmd run tauri -- dev
```

`npm.cmd run dev`는 웹 화면용 서버만 시작합니다. 검사할 항목에 맞는 명령을 선택하세요.

```powershell
npm.cmd run check
npm.cmd test
npm.cmd run test:dom
$env:SNAPPER_BROWSER = 'msedge'
npm.cmd run test:ui
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

- `npm.cmd run preview:ui`는 모의 데이터로 `artifacts/SnapperDrop-0.1.0-UI.html`을 만듭니다. ‘업데이트 체험’도 실제 설치 없이 실행됩니다.
- `npm.cmd run tauri -- dev -- --fixtures=3`으로 합성 사진을 엽니다. [파일 수신 검사](../tests/receiver/index.html)와 [영역 픽셀 검사](../tests/region/index.html)는 로컬 브라우저에서 여세요.
- `npm.cmd run package:windows -- --checks-only`로 설치 전 검사를 실행합니다. `npm.cmd run package:windows`는 `artifacts/` 아래에 내부 검증용 NSIS 설치 후보와 해시, 시험표를 생성합니다. [검증 현황](VERIFICATION.md) · [오류 복구](RECOVERY.md)

## 코드 위치

| 경로 | 역할 |
| --- | --- |
| `src-tauri/src/iced_ui/`, `src-tauri/src/platform/native/` | Iced 화면, Windows 트레이, 단축키와 캡처 선택기 |
| `src-tauri/src/domain/`, `src-tauri/src/storage/` | 작업 상태와 PNG 보관 |
| `src/`, `src-tauri/` | Svelte 화면, TypeScript 상태와 IPC, Tauri 호스트와 권한 설정 |
| `assets/` | [로고 원본](../assets/snapper.svg)과 미리보기. 로고 변경 후 `npm.cmd run icons`로 앱 아이콘 생성 |
| `scripts/`, `tests/` | 빌드·배포 도구, 합성 시료와 자동 검사 |

## 기능별 문서

[제품 기획](PRD.md) · [기술 설계](ARCHITECTURE.md) · [공통 원칙](PRINCIPLES.md) · [개인정보](PRIVACY.md)

| 기능 | 명세 | 작업 | 검증 |
| --- | --- | --- | --- |
| 001 | [네이티브 파일 드래그](../specs/001-native-file-drag/spec.md) | [작업](../specs/001-native-file-drag/tasks.md) | [절차](../specs/001-native-file-drag/quickstart.md) · [결과](../specs/001-native-file-drag/results.md) |
| 002 | [영역 캡처](../specs/002-region-capture/spec.md) | [작업](../specs/002-region-capture/tasks.md) | [절차](../specs/002-region-capture/quickstart.md) · [결과](../specs/002-region-capture/results.md) |
| 003 | [카드와 최근 작업](../specs/003-card-history/spec.md) | [작업](../specs/003-card-history/tasks.md) | [절차](../specs/003-card-history/quickstart.md) · [결과](../specs/003-card-history/results.md) |
| 004 | [실행과 배포](../specs/004-desktop-release/spec.md) | [작업](../specs/004-desktop-release/tasks.md) | [절차](../specs/004-desktop-release/quickstart.md) · [결과](../specs/004-desktop-release/results.md) |
| 005 | [자동 업데이트](../specs/005-auto-update/spec.md) | [계획](../specs/005-auto-update/plan.md) · [작업](../specs/005-auto-update/tasks.md) | [절차](../specs/005-auto-update/quickstart.md) · [결과](../specs/005-auto-update/results.md) |
| 006 | [Iced 전환 검토](../specs/006-iced-migration/spec.md) | [계획](../specs/006-iced-migration/plan.md) · [작업](../specs/006-iced-migration/tasks.md) | [절차](../specs/006-iced-migration/quickstart.md) · [결과](../specs/006-iced-migration/results.md) |
| 007 | [사진 편집과 합치기](../specs/007-photo-tools/spec.md) | [계획](../specs/007-photo-tools/plan.md) · [작업](../specs/007-photo-tools/tasks.md) | [절차](../specs/007-photo-tools/quickstart.md) · [결과](../specs/007-photo-tools/results.md) |
| 008 | [영역·창·전체 화면](../specs/008-capture-modes/spec.md) | [계획](../specs/008-capture-modes/plan.md) · [작업](../specs/008-capture-modes/tasks.md) | [절차](../specs/008-capture-modes/quickstart.md) · [결과](../specs/008-capture-modes/results.md) |
| 009 | [사진 중심의 캡처 카드](../specs/009-capture-card/spec.md) | [계획](../specs/009-capture-card/plan.md) · [작업](../specs/009-capture-card/tasks.md) | [입력](../specs/009-capture-card/contracts/card.md) · [결과](../specs/009-capture-card/results.md) |
| 010 | [Windows 트레이 메뉴](../specs/010-tray-menu/spec.md) | [계획](../specs/010-tray-menu/plan.md) · [작업](../specs/010-tray-menu/tasks.md) | [입력](../specs/010-tray-menu/contracts/menu.md) · [결과](../specs/010-tray-menu/results.md) |
