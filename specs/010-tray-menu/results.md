# 010 · Windows 트레이 메뉴 확인 결과

2026-12-30 · Windows x64 GNU · [명세](spec.md) · [작업](tasks.md)

## 자동 검사

- `shell-iced`에서 85개 통과, 실패 0개. 별도 Windows Graphics Capture 실기기 시험 1개는 실행하지 않았다. 메뉴 생성 중 단축키, 창 식별자, 중복 종료, 포커스 상실, 키보드 순환, 카드 복구, 캡처 순서와 드래그 중 진입 차단을 검사했다. 좌표 계산에는 음수 원점과 100%, 125%, 150%, 200% 배율을 사용했다.
- `card-preview`의 두 시험을 통과했다. 실제 Iced 위젯을 wgpu로 그렸다. `artifacts/010-windows/`의 `light.png`, `dark.png`, `fallback.png`는 메뉴의 밝은 테마, 어두운 테마, 대체 키와 미등록 상태다. 각 행의 왼쪽, 가운데, 오른쪽을 눌러 요청이 일치하는지 확인했다. 009 카드 렌더링도 다시 검사했다.
- 변경한 Rust 파일의 rustfmt 검사와 `node scripts/verify-project.mjs --locked`를 통과했다.

## Windows 합성 창 시험

기존 009 프로세스를 유지한 채 별도 임시 시험 코드로 트레이 클릭 신호를 주입했다. Windows에서 직접 메뉴를 표시하던 첫 구현은 표시 상태와 포커스가 일치하지 않았다. 위치만 Windows에서 지정하고 표시와 포커스를 Iced에 맡긴 뒤 125% 배율에서 메뉴가 345 × 280 물리 픽셀로 열리고 포커스를 받았다. 카드로 포커스를 옮기거나 메뉴 창에 Esc를 전달하면 메뉴가 닫혔다. 설정 선택으로 열린 카드가 설정 화면으로 바뀌었다. 카드가 닫힌 경우도 메뉴 표시와 설정 창 생성 요청까지 확인했다. 이 시험은 실제 알림 영역을 클릭하지 않았다.

임시 시험 코드를 제거한 뒤 `shell-iced`로 빌드했다. 최종 `artifacts/010-windows/SnapperDrop.exe`를 `--fixtures=1`로 실행해 응답과 종료 코드 0을 확인했다. SHA-256은 `A8C7C67F89361381B58AEB0FF5997240AB3C7B6C40B80174CCD02DB29221816C`이다. 009와 같은 GNU 도구 및 링크 설정을 사용했다.

## 다시 확인하기

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --offline --locked --no-default-features --features shell-iced
cargo test --manifest-path src-tauri/Cargo.toml --offline --locked --no-default-features --features card-preview --lib preview_ -- --ignored --test-threads=1
cargo build --manifest-path src-tauri/Cargo.toml --offline --locked --no-default-features --features shell-iced
```

## 미시험 · T005

기존 캡처를 보관한 후 이전 버전을 종료하고 010만 실행한다. 실제 Windows 알림 영역에서 좌우 클릭, 다른 앱 클릭, Esc, 서로 다른 배율의 모니터와 작업 표시줄 경계, 실행 중 테마 변경을 확인한다. 새 캡처에 메뉴가 남지 않는지와 최근 캡처, 설정, 종료도 확인한다. 외부 앱의 실제 파일 수신 시험은 008 T012·T013과 009 T005의 범위를 유지한다.
