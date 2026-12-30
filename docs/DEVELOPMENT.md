# Building SnapperDrop

The supported desktop is Windows 11 x64. Install Rust 1.94 or later and a matching Windows linker. The preview uses the GNU toolchain with `windres` on PATH. MSVC builds need `rc.exe` from the Windows SDK on PATH. [build.rs](../build.rs) embeds the multi-size [icon](../icons/SnapperDrop.ico) and Cargo version in the executable. Run these commands at the repository root.

```powershell
cargo run --locked
cargo test --locked
cargo test --release --locked
cargo build --release --locked
```

Quit other versions from the tray before testing. The default action opens the most recent card. Use `--capture` to open the picker or `--recent` to show the card. Debug builds accept `--fixtures=3` for a synthetic drag test.

For the complete suite, use a Windows desktop with graphics support. The ignored tests draw synthetic cards in both languages, capture two overlapping test windows and temporarily register Ctrl + Alt + Shift + F5 and F6. They do not read user applications. Run them serially.

```powershell
cargo test --locked --all-features -- --include-ignored --test-threads=1
```

The renderer writes images under `artifacts/009-windows/{en,ko}` and `artifacts/010-windows/{en,ko}`. Keep user screenshots out of fixtures. See [platform checks and next steps](ROADMAP.md) and the [release checklist](RELEASE.md).

## 한국어 개발 안내

`main`은 [Rust](../Cargo.toml)와 [Iced](../src/iced_ui/)를 사용하는 단일 Cargo 패키지입니다. Windows 11 x64에서 실행합니다. 앱을 빌드하는 데 Node.js나 웹 프런트엔드 도구는 필요하지 않습니다.

## 빌드와 실행

Rust 1.94 이상과 Windows용 링커를 준비하세요. EXE 아이콘과 버전 정보를 넣기 위해 GNU는 `windres`, MSVC는 Windows SDK의 `rc.exe`가 PATH에 있어야 합니다. GNU 도구 모음으로 검증한 환경은 [검증 기록](../specs/011-iced-only/results.md)에 적었습니다. 첫 빌드에는 의존성을 받기 위한 인터넷 연결이 필요합니다. 프로젝트 루트에서 PowerShell을 열고 실행하세요.

```powershell
cargo run --locked
cargo build --release --locked
```

배포용 빌드의 실행 파일은 `target/release/snapperdrop.exe`입니다. 실행 중인 앱이 있으면 새 프로세스는 기존 앱에 요청을 전달합니다. 다른 빌드를 시험하기 전에 필요한 사진을 저장하고 트레이에서 종료하세요.

| 인자 | 동작 |
| --- | --- |
| `--recent` | 최근 캡처 카드를 열기. 인자가 없을 때도 같습니다. |
| `--capture` | 사용자가 촬영 대상을 선택할 수 있도록 캡처 도구 열기 |
| `--fixtures=3` | 디버그 빌드에서만 합성 PNG 1~5장으로 드래그 시험 |

## 테스트

```powershell
cargo test --locked
cargo run --locked -- --fixtures=3
cargo test --locked --features card-preview --lib preview_ -- --ignored --test-threads=1
```

마지막 명령은 GPU와 Windows 글꼴을 사용해 합성 카드와 메뉴를 `artifacts/`에 그립니다. 실제 드래그 수신과 촬영은 별도로 검증합니다. [영역·창·화면 시험](../specs/008-capture-modes/quickstart.md) · [카드 시험](../specs/009-capture-card/results.md) · [트레이 시험](../specs/010-tray-menu/results.md)

## 코드 위치

| 경로 | 역할 |
| --- | --- |
| [src/iced_ui](../src/iced_ui/) | 카드, 트레이 메뉴, 편집기와 작업 처리 |
| [src/platform](../src/platform/) | 모니터, 선택기, 단축키, 트레이 아이콘과 파일 드래그 |
| [src/app](../src/app/) | 작업 목록과 파일 전달 수명 |
| [src/domain](../src/domain/) | 캡처, 편집, 드래그와 만료 규칙 |
| [src/storage](../src/storage/) | PNG, 축소본과 임시 파일 정리 |
| [tests/fixtures](../tests/fixtures/) | 디버그와 테스트용 합성 PNG |

[언어 문구](../src/i18n.rs) · [설정과 단축키 규칙](../src/preferences.rs) · [공통 원칙](PRINCIPLES.md) · [제품 기획](PRD.md) · [기술 설계](ARCHITECTURE.md) · [개인정보](PRIVACY.md) · [배포 절차](RELEASE.md)

## 이전 구현

기존 Tauri 앱, 웹 프런트엔드, 설치 및 업데이트 도구, 웹 수신 시험 페이지는 [legacy/tauri](https://github.com/yono92/snapperdrop/tree/legacy/tauri)에 보관했습니다. 001~010 문서 중 이전 경로와 명령은 해당 시점의 기록입니다. 현재 구조로 바뀐 범위와 이전 버전 실행 방법은 [011 전환 기록](../specs/011-iced-only/plan.md)에 있습니다.
