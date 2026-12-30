# 006 · 전환 후보 검증 순서

**현재 시험 범위** Windows의 `shell-iced` 시험판에서는 직접 영역을 선택하고 카드를 조작할 수 있다. 드래그 검증용 합성 시료는 별도 모드다. 기본판은 Tauri이며 `lazy-card` 비교, 설치본 갱신과 성능 실측은 [후속 작업](tasks.md)에 남아 있다.

## 1. 설계 파일 확인

먼저 [명세](spec.md), [계획](plan.md), [조사](research.md), [상태 모델](data-model.md), [계약](contracts/)과 [작업 목록](tasks.md)을 확인한다. 아래 명령은 프로젝트 루트의 PowerShell에서 실행한다.

## 2. 기준판과 실험 빌드

[개발 환경](../../docs/RELEASE.md), Rust 1.94 이상, Node 24, 검토한 두 잠금 파일과 기준 소스를 준비한다. 표준 채널은 비활성으로 둔다. 다른 세션의 수정 도중 측정을 시작하지 않는다. 명령이 실패하면 해당 결과를 보류한다.

```powershell
npm.cmd run doctor
npm.cmd ci
npm.cmd run verify
npm.cmd test
npm.cmd run test:dom
cargo test --manifest-path src-tauri/Cargo.toml --locked
cargo test --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced
cargo tree --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced -e normal
```

기본판의 기존 권한 시험, C의 창 역할·수명·실패 복구 시험이 실제로 실행됐는지 본다. C의 런타임 의존성에서 Tauri와 Wry가 없어야 한다. 호스트 동시 선택과 무선택은 빌드가 거부해야 한다. 최적화판 시험은 T015 이후에 추가한다.

## 3. 최소 시험과 중단 지점

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced -- --fixtures=3
```

1. 디버그용 C를 하나만 띄우고 [로컬 수신 검사](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/receiver/index.html)의 ‘개발용 합성 시료’를 고른다. 가운데 한 장과 등껍질 세 장을 각각 파일 관리자와 브라우저에 놓는다. Esc와 거부 뒤 같은 카드에서 다시 시도한다. 원래 누름이 끝나기 전에 실제 OS 드래그가 시작돼야 한다.
2. Windows부터 macOS, Xfce X11, GNOME·KDE의 네이티브 Wayland에서 반복한다. 각 송신·수신 앱의 실제 세션을 기록한다. [계약](contracts/desktop.md)을 지킬 수 없으면 해당 경로를 먼저 해결하고 전면 이전을 보류한다.
3. 첫 검증 통과 후 시료를 1장·5장으로 바꾸고 [001 절차](../001-native-file-drag/quickstart.md)의 전체 수신 시험을 수행한다. 브라우저의 최초 읽기는 별도 시료로 즉시·30·590·610·899초를 각각 확인한다. 디버그 시료와 실제 설치본 결과를 분리한다.

### Windows에서 직접 캡처하고 편집하기

이전 Iced 시험판이 실행 중이면 필요한 사진을 먼저 보관하고 트레이의 ‘SnapperDrop 시험판 종료’를 누른다. ×는 카드만 닫는다. 같은 로그인 세션에서 두 번째 실행은 기존 시험판으로 요청을 전달한다.

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --locked --no-default-features --features shell-iced -- --recent
```

1. [영역 검사](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/region/index.html)를 열고 카드·트레이에서 ‘새 캡처’(기존 006은 ‘영역 캡처’)를 선택하거나 Ctrl+Shift+F9를 누른다. `--capture` 실행도 가능하다. 시작한 모니터 안에서 사각형을 드래그한다. Esc와 오른쪽 버튼은 취소다. [008](../008-capture-modes/quickstart.md)부터 창 단위와 선택한 모니터 전체 촬영을 별도로 확인한다.
2. ‘한 장 더’로 같은 작업에 최대 5장까지 추가한다. 취소·화면 구성 변경 시 앞서 찍은 사진이 그대로인지 확인한다. 사진마다 한 장 복사·빼기를 확인하고, 한 장과 ‘모두 끌기’의 수신 파일을 별도로 대조한다.
3. 포인터를 빼고 6초간 기다려 접기, Enter로 펼치기, ×로 닫기를 시험한다. Ctrl+Shift+F10 또는 트레이의 ‘최근 캡처 열기’로 불러온다. 카드에서 R을 누르고 숫자 1~5로 작업을 고른다. 최대 5개 작업을 10분간 보관한다. 키가 이미 쓰이면 설정에서 Ctrl+Shift+F7·F8을 각각 시도한다.
4. 사진이 있는 카드에서 E로 편집을 연다. 숫자로 한 장을 고르거나 H·V로 전체를 가로·세로로 합친다. 대상을 바꾸면 표시가 초기화된다. M은 가리기, A는 화살표다. 드래그, 두 지점 클릭 또는 방향키와 Enter로 두 점을 지정한다. Shift를 누르면 방향키 이동 폭이 커진다. Esc는 현재 표시나 편집을 취소한다.
5. Ctrl+Z·Ctrl+Y로 실행 취소·다시 실행을 시험한다. 한 장은 ‘편집 적용’, 여러 장은 ‘가로로 합치기’ 또는 ‘세로로 합치기’를 누른다. Ctrl+Enter로도 적용할 수 있다. 가리기와 화살표는 합쳐서 32개까지다. 한 변이 32,768픽셀을 넘거나 전체가 4,800만 픽셀을 넘으면 다른 배치로 다시 시도한다. 편집한 한 장만 전달되는지 확인하고 ‘원본으로 되돌리기’에서 취소와 확인을 각각 검증한다. 이전 006 시험판의 버튼 이름은 ‘결과 PNG 만들기’와 ‘원본으로 복귀’다.

## 4. 세 빌드 비교와 기능 회귀

세 빌드 비교는 T015에서 B를 준비한 뒤 수행한다. 앞의 Windows 기능 시험은 독립적으로 진행할 수 있다.

Windows에서 다음 명령을 각각 실행한다. A와 B는 다음 빌드를 시작하기 전에 해당 실행 파일을 별도 시험 위치에 보존하고 해시와 버전을 기록한다. 빌드 전후 잠금 파일 일치를 확인한다.

```powershell
npm.cmd run tauri -- build --no-bundle
npm.cmd run tauri -- build --no-bundle --features lazy-card
cargo build --manifest-path src-tauri/Cargo.toml --release --locked --no-default-features --features shell-iced
```

- [영역 검사](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/tests/region/index.html)로 촬영하고 [비교 절차](contracts/benchmark.md)의 단일·이중 모니터, 빈 대기·5장 보유, 첫 호출·반복 호출과 100회 반복을 측정한다. 세 빌드는 같은 조건에서 하나씩 실행한다.
- 예비 판정이 통과하면 [002](../002-region-capture/quickstart.md), [003](../003-card-history/quickstart.md), [004](../004-desktop-release/quickstart.md)를 C에서 반복한다. 배율·취소·묶음 삭제·재호출·클립보드·단일 실행·대체 경로를 확인한다. 실제 설치 후보에서는 시료 인자가 거부되고 직접 찍은 패턴이 전달돼야 한다.
- [005 모의 시험](../005-auto-update/quickstart.md)과 [이전 계약](contracts/upgrade.md)을 검증한다. 004 T011과 005 T031의 근거가 준비되면 격리한 시험 계정에서 두 갱신 경로를 각 3회 수행한다. 개발 실행 파일로 설치본 시험을 대체하지 않는다.
- [007 편집·합치기](../007-photo-tools/quickstart.md)를 Iced 후보에서 반복한다. 가리기·화살표, 2·3·5장 양 방향 합치기, 키보드 조작, 결과만 복사·드래그, 확인 후 복귀와 두 세대의 드롭 후 899초 첫 읽기를 각각 기록한다. 공통 Rust 시험은 후보 UI나 실기기 수신의 증거로 쓰지 않는다.
- 모든 기능을 갖춘 최종 후보로 전체 성능 비교를 반복한다. [결과표](results.md)에 성공·실패·미시험을 구별하고 실험 중단, 보류, 채택 제안 중 하나를 근거와 함께 기록한다. 이 절차에는 외부 게시나 기본판 전환 명령이 없다.
