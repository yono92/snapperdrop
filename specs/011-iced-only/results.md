# 011 · Rust와 Iced 단일 빌드 확인 결과

2026-12-30 Windows x64에서 Rust 1.101.0 GNU, w64devkit과 Iced 0.14.0으로 확인했다. Cargo의 로컬 의존성 캐시를 사용했다. 개발·시험 프로필의 디버그 정보는 0으로 설정했다.

## 자동 검사

| 검사 | 결과 |
| --- | --- |
| 루트에서 `cargo build --locked`와 `cargo build --release --locked` | 성공 |
| `cargo test --locked`와 `cargo test --release --locked` | 각각 69개 통과, 실패 0개. 기본 실행에서 제외된 창 캡처 검사는 별도로 실행했다. |
| [Windows 창 캡처 검사](../008-capture-modes/quickstart.md#windows-창-캡처-자동-시험) | 겹친 합성 창 2개를 대상으로 1개 통과 |
| [카드와 메뉴 렌더링](../../docs/DEVELOPMENT.md#테스트) | `card-preview` 2개 통과 |
| `cargo test --locked --all-features -- --include-ignored --test-threads=1` | 위 기본 검사와 별도 검사를 합쳐 전부 다시 실행했다. 72개 통과, 실패 0개, 제외 0개. |
| 디버그 실행 파일 | 처음 한 장으로 실행했을 때 닫기 요청 후 프로세스가 남아 시험 인스턴스를 정리했다. 창이 열린 뒤 기다려 한 장과 세 장으로 각각 재검사했고 모두 응답하고 종료 코드 0을 반환했다. 첫 현상의 원인은 확정하지 못했다. |
| 릴리스 실행 파일 | 디버그 전용 `--fixtures=1`을 거부했다. 종료 코드 1을 확인했다. |

Tauri 전용 검사와 웹 UI 검사는 [보관 브랜치](https://github.com/yono92/snapperdrop/tree/legacy/tauri)에 남겨 두었다. 전환 전의 전체 시험 개수에는 이 검사들이 포함된다.

## 소스 및 배포 확인

- 기존 소스와 복구 절차는 [전환 계획](plan.md#이전-방법)에 기록했다. 원격 보관 브랜치와 기존 커밋 `d7e4d19`가 일치한다.
- 문서의 상대 경로 388개와 보관 커밋의 경로 58개를 각각 저장소 파일 목록과 대조했다. 찾을 수 없는 경로는 없었다.
- [Windows 미리보기 1](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1)의 원격 태그는 `33b43e8`을 가리킨다. README에 있는 공개 ZIP 링크의 HTTP 응답은 200이었다. 이번 빌드는 배포하지 않았다.

## 미시험 · T005

실제 화면에서 사용자가 선택하는 영역·창·모니터 촬영, 편집과 트레이 조작, 탐색기와 브라우저의 한 장·묶음 파일 수신은 이번에 재검증하지 않았다. 기존 008 T012·T013, 009 T005와 010 T005의 실기기 항목도 유지한다. MSVC와 다른 운영체제는 시험하지 않았다.
