# 005 · 업데이트 배포 방식과 선택 근거

2026-12-30 · [기능 명세](spec.md) · [구현 계획](plan.md)

## 1. 사용자는 어디서 받는가

**결정** 소스는 비공개 [yono92/snapperdrop](https://github.com/yono92/snapperdrop)에서 관리한다. 일반 사용자용으로는 별도 공개 저장소 `yono92/snapperdrop-releases`의 GitHub Releases를 제안한다. 이 이름과 아래 주소는 설계값이다. 공개 저장소를 만들거나 설치본을 게시한 적은 없다.

| 용도 | 공개를 승인한 뒤 사용할 경로 |
| --- | --- |
| 첫 설치 및 복구 | 배포 저장소의 README와 `/releases/latest` |
| 앱의 버전 확인 | `/releases/latest/download/latest.json` |
| 특정 버전 설치 | `/releases/download/v0.1.1/SnapperDrop_0.1.1_x64-setup.exe` |

**이유** 로그인 없는 다운로드를 제공하면서 소스와 내부 시험 자료의 공개 범위를 제한할 수 있다. 설치 파일 주소는 버전에 고정한다. [GitHub 릴리스 링크](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases)와 [공개 리소스 조회 조건](https://docs.github.com/en/rest/releases/releases)을 기준으로 한다.

**대안** 비공개 저장소의 릴리스는 접근 권한이 필요하다. 앱에 배포 계정 토큰을 넣지 않는다. 전용 업데이트 서버는 향후 단계적 배포가 필요할 때 검토한다. 공개 승인 전에는 실제 주소를 활성화하지 않고, 통제된 별도 HTTPS 시험 환경에서만 시험한다.

## 2. 서명과 다운로드

**결정** Windows x64 직접 설치본에 Tauri Updater 2.14.1의 Rust 인터페이스를 적용하는 안을 채택한다. 004의 Tauri 2.13.1·NSIS 현재 사용자 설치 설정을 유지한다. [공식 가이드](https://v2.tauri.app/plugin/updater/)의 권고에 맞춰 005 검증에는 Rust 1.94 이상을 사용한다. [크레이트의 최소 버전 선언](https://docs.rs/crate/tauri-plugin-updater/2.14.1/source/Cargo.toml)과 실제 프로젝트 잠금 빌드의 요구사항은 따로 확인한다.

**이유** [플러그인 소스](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/updater.rs)에서 지원하는 `restore_update`로 제한된 크기의 응답을 파싱하고 `verify`, `install`을 분리할 수 있다. Rust의 전송 계층은 취소, 용량 및 리디렉션을 제한한다. 내려받기 종료 이벤트만으로 서명 통과를 판정하지 않는다. [설치 전 검증 동작](https://docs.rs/tauri-plugin-updater/2.14.1/tauri_plugin_updater/struct.Update.html)을 따른다.

**대안** 다운로드와 설치를 한 번에 수행하면 최근 사진을 저장할 시간을 주기 어렵다. 웹뷰에는 원격 주소 지정 권한과 플러그인 직접 실행 권한을 주지 않는다.

**서명 순서** 앱·설치 파일의 [Windows 코드 서명](https://v2.tauri.app/distribute/sign/windows/)을 완료하고 그 설치 파일을 Tauri 업데이트용 키로 버전과 함께 서명한다. [CLI의 번들 서명](https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-cli/src/bundle.rs)과 [서명 버전 검사 설정](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/config.rs)을 함께 확인한다. 검증에 사용한 바이트가 바뀌면 재서명과 재시험이 필요하다. 해시는 파일 대조에만 쓴다.

## 3. Windows 종료와 재실행

**결정** 설치 승인 직전에 작업 상태와 배포 정보를 다시 검증한 뒤, 남은 파일 유예와 목표 버전을 먼저 기록한다. 기존 004 종료 경로와 별도로 이 절차를 시험한다.

**이유** [기본 종료 훅](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/lib.rs)과 [Windows 설치 경로](https://github.com/tauri-apps/plugins-workspace/blob/updater-v2.14.1/plugins/updater/src/updater.rs)를 보면 설치기 실행 전에 앱 리소스 정리가 시작된다. 설치기 호출 성공 시 프로세스가 종료될 수 있다. 기존 `RunEvent::Exit`만으로는 전달 사본 보존을 보장할 수 없다.

**대안** 설치기가 재실행하도록 `passive` 모드를 쓰고 앱 자체 재실행은 생략한다. 설치 취소·재시작 실패는 다음 정상 기동 또는 외부 복구 안내에서 판정한다. 이전 인자에 있던 `--capture`의 자동 재실행을 막는다. 자동 하위 버전 설치를 허용하지 않는다.

## 4. 검증·승인·철회

**결정** 먼저 004 로컬 빌드 도구로 후보 생성과 검증을 자동화한다. 비공개 저장소의 GitHub Actions는 검토된 버전의 빌드·검증만 담당한다. 서명과 공개 권한을 분리하고 담당자가 승인한 파일만 배포 저장소의 초안에 첨부한다. [불변 릴리스](https://docs.github.com/en/code-security/concepts/supply-chain-security/immutable-releases)를 적용해 확정 파일의 교체를 막는다.

**이유와 대안** [기본 GITHUB_TOKEN](https://docs.github.com/en/actions/concepts/security/github_token)은 워크플로 저장소에 한정된다. 첫 공개는 배포 담당자가 별도 승인한다. 후속 자동화에는 배포 저장소에만 쓰기 가능한 [GitHub App](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/making-authenticated-api-requests-with-a-github-app-in-a-github-actions-workflow)을 고려한다. 태그 푸시만으로 공개하지 않는다.

**철회 한계** 배포 중단 시 정상 릴리스로 최신 지정을 바꾸고 문제가 된 릴리스 전체를 회수한다. [임시 리디렉션과 캐시](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api) 때문에 전 세계 동시 철회는 보장하지 않는다. 설치 직전 최신 상태를 재조회하고 검증 불가 시 중단한다. 이미 설치된 버전은 더 높은 수정본으로 복구한다.
