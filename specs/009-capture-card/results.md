# 009 · Windows 캡처 카드 확인 결과

2026-12-30 · Windows x64 GNU · [명세](spec.md) · [입력 계약](contracts/card.md) · [작업](tasks.md)

## 확인한 범위

- SC-001·004 Iced 0.14의 실제 카드 위젯을 wgpu로 창 없이 렌더링했다. 합성 무늬 기준으로 한 장의 밝은 화면과 어두운 화면, 빈 화면, 메뉴, 2~5장, 설정, 기록, 접힌 상태, 삭제 확인, 편집까지 13개 PNG를 `artifacts/009-windows/`에 만들었다. 원본 사진과 사용자 화면은 시험에 쓰지 않았다. 운영체제가 합성하는 창 그림자는 이 PNG에 포함되지 않는다.
- SC-002·003 합성 마우스 입력으로 사진, 복사·편집·추가, 상단 세 버튼, 메뉴 각 항목과 바깥 클릭, 2~5장의 개별·전체 드래그 대상 메시지를 검사했다. 열린 메뉴의 자동 접기 방지, Esc와 포커스 이탈, 가로·세로 비율별 크기도 검사했다.
- Iced Rust 일반 시험 79건 통과. 008의 실제 창 캡처 시험 1건은 이번에 실행하지 않았다. 별도 `card-preview` 렌더링·입력 검사 1건 통과. 기본 Tauri Rust 라이브러리 시험 75건 통과. `node scripts/verify-project.mjs --locked` 통과.
- Windows 개발 실행 파일 `artifacts/009-windows/SnapperDrop.exe`를 만들었다. 합성 모드 `--fixtures=1`로 창 응답을 확인했고 그 창을 닫았을 때 종료 코드가 0이었다. 시험 실행 파일 SHA-256은 `8D1670FC556C8CBB62297CEE53E3EA5C29286E388FE554B7CF2FB9A07022709E`다. 설치본이나 배포용 서명 빌드는 아니다.

## T006 · 카드 로고 깜빡임 수정

기존 코드는 뷰를 만들 때마다 내장 PNG로 새 이미지 핸들을 생성했다. Iced가 각 핸들을 다른 이미지로 간주하고 비동기로 읽는 동안 첫 프레임에 로고가 빠졌다. 고정 로고만 한 번 디코딩하고 동일한 RGBA 핸들을 일반 카드, 접힌 카드와 묶음 손잡이에 사용하도록 바꿨다. 캡처 이미지와 기록의 보관 범위는 그대로다.

기존 화면 검사는 한 뷰를 세 번 그린 뒤 마지막 프레임만 검사했다. 매번 뷰를 새로 구성해 첫 프레임의 로고 위치를 검사하도록 바꾸자 수정 전 빈 카드에서 실패했다. 수정 후 13개 화면 × 3회 모두 통과했다. 2~5장의 손잡이 로고도 따로 대조했다. Iced 일반 시험 79건 통과, 기존 Windows 창 촬영 시험 1건은 제외했다.

수정 파일 `artifacts/009-windows/SnapperDrop-logo-fix.exe`는 `--fixtures=3`으로 실행해 응답과 정상 종료를 확인했다. SHA-256은 `701755747C76AF0529910402BBBC209E352520288D428EFCC3BADC5BEB4EAAF5`다. 사용자의 실제 화면에서 장시간 관찰한 결과는 미시험이다.

## 다시 확인하기

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features shell-iced
cargo test --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features card-preview --lib preview_card_states -- --ignored --test-threads=1
cargo build --locked --manifest-path src-tauri/Cargo.toml --no-default-features --features shell-iced
```

이 환경에서는 초기 GNU 도구 조합으로 링크 실패와 시험 프로세스 종료가 발생했다. 최종 Iced 빌드는 프로젝트에 준비된 Rust 1.101.0 GNU와 w64devkit의 bin 경로를 사용했다. `RUSTFLAGS`는 `-Clink-self-contained=yes -Clink-arg=-Wl,--stack,16777216`, 개발·시험 프로필의 디버그 정보는 0이었다. 기존 008 산출물을 교체하지 않았다.

## 미시험 · T005

Windows 표시 배율 변경, 실행 중 시스템 테마 전환과 실제 창 그림자, 진짜 사진의 메뉴·편집 복귀, 탐색기와 브라우저의 한 장·묶음 수신은 미시험이다. 008의 T012·T013 및 006의 기본판 전환 조건은 유지한다.
