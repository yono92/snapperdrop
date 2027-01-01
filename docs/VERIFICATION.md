# SnapperDrop 0.1.0 검증 기록

## 2027-01-01 · 0.1.0-preview.7 공개판

[공개 파일과 체크섬](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.7) · [소스 변경 내역](https://github.com/yono92/snapperdrop/compare/v0.1.0-preview.6...v0.1.0-preview.7) · [네 플랫폼 검증](https://github.com/yono92/snapperdrop/actions/runs/53107166670) · [Windows 업데이트 시험](https://github.com/yono92/snapperdrop/actions/runs/53108261022)

공개 태그는 `7f34ab8`이다. [캡처 도구](../specs/018-capture-tools/spec.md)와 [선택적 MCP 연동](MCP.md)을 모두 포함한다. 공개한 ZIP 두 개, 서명된 버전 안내 두 개, 합산 체크섬 파일을 로그인 없이 내려받아 로컬 원본과 대조했다. 두 ZIP의 실행 파일에서 MCP 초기화와 도구 5개 조회를 확인했다. 외부 AI 서비스에 실제 캡처를 전송하지 않았다.

| 배포 파일 | SHA-256 |
| --- | --- |
| SnapperDrop-Windows-x64.zip | `fb1c1423c8ba1cb7020dbbd4d88cd9c4c171db9c989ca3baf4178c39ddec8b2e` |
| SnapperDrop-Linux-x64.zip | `466d23e8d35d8aa19fe7024d996810cf7735b1d3853272547404f463a16f16f4` |

- Windows에서 데스크톱 시험 138개, 배포 도구 시험 9개와 MCP 표준 입출력 시험을 통과했다. 최적화 빌드의 앱 시험은 129개를 통과했다. 서명된 미리보기 6과 7의 파일로 교체, 실패 후 복구 및 사용자 파일 보존을 확인했다. 공개 EXE에 Authenticode 서명은 없다. 로컬 MSIX는 생성·압축 해제만 검사했으며 배포에서 제외했다.
- Linux에서 X11 앱 시험 120개, 배포 도구 시험 4개, MCP 표준 입출력 시험과 Weston 클립보드·포털 오류 시험을 통과했다. 실제 미리보기 6 실행 파일에 손상된 패키지를 전달했을 때 이전 버전이 다시 열렸다. 정상 패키지로 교체한 뒤 미리보기 7의 카드가 열렸다. 각 경우 설치된 파일 전체를 원본 ZIP과 비교했다.
- GitHub의 Windows 재시작 시험에서 공개된 미리보기 6과 7을 다운로드했다. 업데이트 성공과 손상된 파일을 받았을 때의 복구 모두 첫 카드 창이 열리는 것까지 확인했다.
- 두 플랫폼의 서명된 안내를 활성화한 후 해당 배포 커밋의 각 운영체제용 앱 코드로 공개 안내와 ZIP을 다시 받아 서명, 파일 해시와 압축 구조를 검증했다. 새 설정으로 실행한 Linux 미리보기 6도 첫 자동 확인에서 미리보기 7을 찾았다.
- Windows x64, Linux x64, Apple Silicon 및 Intel Mac의 GitHub Actions 빌드와 패키지 생성이 통과했다. 두 Mac에서 합성 데이터로 카드 창을 띄웠다. macOS Developer ID 서명, 공증과 실제 화면 기록 권한 시험은 남아 있어 공개 대상에서 제외했다.

## 2027-01-01 · 0.1.0-preview.7 캡처 도구 개발판

[018 캡처 도구](../specs/018-capture-tools/spec.md)의 변경을 공개판에서 분리해 로컬로 검증했다. 같은 작업 폴더에서 개발 중인 MCP 기능은 이 후보의 대상에서 제외했다. 아래 수치는 공개판 성능 보증이나 실물 모니터에서 측정한 FPS가 아니다.

### Windows 드래그와 메모리

동일한 디버그 설정에서 선택 경계가 바뀔 때 GDI 메모리 비트맵을 그리는 작업 256회와 Win32 메시지 전달 180회를 따로 측정했다.

| 시험 | 변경 전 중앙값 / 95백분위수 | 변경 후 중앙값 / 95백분위수 |
| --- | --- | --- |
| QHD 2대 합성 비트맵 | 213.2 / 506.0 µs | 43.9 / 80.1 µs |
| 4K 2대 합성 비트맵 | 259.3 / 549.5 µs | 45.8 / 83.1 µs |
| 144Hz 기준 메시지 전달 간격 | 7.015 / 7.296 ms | 7.015 / 7.245 ms |

메시지 전달 간격 변화는 작았다. 페인트 비용 감소만 확인할 수 있다. 화면 합성, 물리 입력부터 표시까지 걸리는 시간, 실제 혼합 배율 디스플레이와 GPU 메모리는 추가 측정이 필요하다.

4K 합성 이미지 5장 저장 및 순차 읽기는 동일 조건의 단일 비교에서 34.60초에서 29.35초로 줄었다. 다른 빌드와 동시에 별도 프로세스에서 재측정한 시간은 43.04초, 관찰한 최대 작업 집합은 47,869,952바이트(45.7MiB)였다. 이 수치는 저장소 테스트에 한정된다.

Windows에서 캡처 기능을 분리한 사본으로 데스크톱 시험 128개, 최적화 빌드 시험 120개, 배포 도구 시험 9개를 통과했다. 4K 메모리 시험은 별도로 실행했다. 카드 닫기·생성·저장 중 트레이 요청, 고정 창 종료 순서, 설정과 도구 메뉴의 한영 렌더링 및 클릭, 캐시 서명 오류, 실패 후 재확인과 교체 실패 복구를 검사했다. 실제 Windows 알림 영역 연속 클릭과 공개 버전 간 업데이트는 이번에 재현하지 않았다. MCP 작업이 포함된 작업 폴더에서도 기본 앱 시험 129개와 배포 도구 시험 9개를 통과했다.

첫 Windows 후보의 실행 파일에서 Cargo 캐시의 로컬 사용자 경로가 검출돼 해당 빌드를 폐기했다. 빌드 경로 치환 범위를 수정한 뒤 다시 생성한 ZIP과 MSIX는 경로 검사를 통과했다. 두 패키지에서 추출한 실행 파일의 SHA-256이 일치했다. MakeAppx로 MSIX를 다시 풀어 매니페스트 및 파일을 검증했다. 로컬 테스트 ID의 시작 작업은 꺼져 있었다. 서명, 설치, 로그인, 제거는 시험하지 않았다.

### Linux와 macOS

Ubuntu 22.04의 격리된 Xvfb에서 앱 110개와 배포 도구 4개 시험이 통과했다. 120 × 60 영역을 두 번 이동한 뒤 120 × 108 합성본의 모든 픽셀을 비교했다. 녹화한 GIF를 디코딩해 두 화면 상태와 약 5초의 재생 시간을 확인했다. 임시로 준비한 Tesseract와 한국어·영어 데이터로 설정 예시 이미지의 텍스트를 읽었다. 별도 Weston 세션에서 PNG 클립보드 왕복과 포털 미지원 처리 1개를 통과했다. GNOME·KDE의 실제 포털 선택기는 미검증이다.

Apple Silicon과 Intel macOS 대상은 Rust 교차 컴파일 검사를 통과했다. 의존성 `block 0.1.6`의 향후 Rust 호환성 경고가 남았다. 승인된 공증 응답만 통과하는 검사를 Linux에서 실행했다. 실제 서명·공증과 Mac에서의 실행은 검증하지 않았다.

### 로컬 후보

각 파일의 SHA-256을 검증했다. Linux ZIP은 새 폴더에 풀어 격리된 X11 화면에서 실행했고 360 × 178 카드 창이 생성됐다. 이 후보들은 공개 업데이트를 사용하지 않는다.

| 파일 | SHA-256 |
| --- | --- |
| SnapperDrop-Windows-x64.zip | `21563084bfe948d9fbb98bbd67b9f5ed8c2b746683ebb0eafd7f926625a73bd3` |
| SnapperDrop-LocalTest-x64.msix | `1487c7484497c3a78f5bf926b823c83eda28af1f9bc558fffb6b5f5c10bc7a18` |
| SnapperDrop-Linux-x64.zip | `e9b7f73d1e07c1a84b62d5f3b86606bab4cdf330eb941e1cd164f84cfa08b595` |

## 2027-01-01 · 0.1.0-preview.6

[배포 파일과 체크섬](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.6) · [네 플랫폼 빌드](https://github.com/yono92/snapperdrop/actions/runs/53092458414) · [변경 내역](https://github.com/yono92/snapperdrop/compare/v0.1.0-preview.5...v0.1.0-preview.6)

태그 `d278ccf`의 네 빌드가 통과했다. Windows와 Linux x64의 공개 ZIP 2개, 업데이트 안내 2개와 합산 체크섬을 인증 없이 다시 받아 원본과 대조했다. 두 운영체제의 앱 코드에서 공개 업데이트 안내와 ZIP을 직접 내려받아 서명, 압축 내용과 실행 파일 해시를 확인했다. 새 설정으로 시작한 Linux 앱의 첫 자동 확인도 미리보기 6을 기록했다.

### Windows 11 x64

- 로컬 데스크톱 시험 114개와 배포 도구 시험 7개를 통과했다. 4K 저장소 측정은 별도 프로세스로 분리했다. 배포 빌드의 기본 시험은 108개를 통과했다.
- 캡처 저장 중, 카드가 열리는 중, 최근 카드 요청과 트레이 클릭이 겹칠 때 설정을 한 번 열도록 시험했다. 이전 창의 준비 신호는 무시한다. 실제 Windows 알림 영역 클릭과 탐색기 창까지 마우스로 끄는 동작은 남아 있다.
- 임시 폴더에서 Windows 셸의 `IDataObject`와 `IDropTarget`을 이용해 복사 취소와 재시도를 시험했다. 한글과 공백을 포함한 경로에서 PNG 1·3·5장을 복사한 뒤 전부 원본과 바이트 단위로 대조했다. 브라우저 입력은 아래 Linux 환경에서 확인했다.
- Print Screen 및 다른 단축키 등록 충돌과 복구, 별도 저장 프로세스의 비정상 종료 후 재실행 정리를 확인했다. MSIX를 생성하고 풀어 기본 꺼짐인 시작 작업을 확인했다. 실제 계정 재로그인, Store 제출과 조직 정책은 시험하지 않았다. [기본 캡처 앱 조사](../specs/012-windows-integration/results.md)
- 2560×1440 모니터 두 대의 보고 주사율은 143Hz였다. 합성 비트맵에 선택 영역을 그리는 GDI 작업 256회에서 두 화면 기준 중앙값과 95백분위수는 QHD 0.192/0.447ms, 4K 0.247/0.527ms였다. 디스플레이 프레임률, 마우스 지연 및 혼합 배율 실측은 별도로 필요하다.
- 4K 합성 이미지 5장 저장과 순차 읽기는 약 0.60초 걸렸다. 저장소 시험 프로세스의 최대 작업 집합은 약 44~59MiB였다. 아래 Linux 측정만 앱 전체를 포함한다.

### Linux x64 실험판

- WSL의 Ubuntu 22.04에서 개인 화면과 분리한 Xvfb를 사용했다. 호스트와 X11 시험 97개, 배포 도구 시험 3개, Weston 시험 1개를 통과했다. 배포 앱의 모드 선택 버튼으로 X11 시계 창과 모니터를 각각 캡처했다. 저장한 PNG는 창과 같은 251×187, 화면과 같은 1280×900이었다.
- 배포 ZIP을 풀어 GNOME Shell 42.9와 KDE Plasma 5.24.7에서 각각 앱을 시작하고 두 번째 실행의 캡처 요청으로 183×128 PNG를 만들었다. 실제 GNOME·KDE Wayland의 포털 권한, 단축키, 상태 메뉴와 혼합 배율은 미검증이다.
- 같은 소스의 합성 카드에서 Thunar 4.16.10으로 드롭했다. 마우스를 놓기 전에 경로를 미리 요구하는 경우를 재현하고, 버튼을 놓은 뒤 다시 제안하도록 수정했다. 단일 파일 복사와 3·5장 전체의 바이트 일치를 확인했다. Falkon에서 외부 전송이 없는 로컬 파일 입력란에 1·3·5장을 드롭하고 브라우저가 디코딩한 이미지 순서와 크기를 확인했다.
- 배포 앱으로 가상 화면의 3840×2160 영역을 20번 연속 캡처했다. 매번 새 묶음을 만들었고 다섯 번째부터 보관 PNG는 5개였다. 5·10·15·20회 시점의 앱 RSS는 각각 233·250·252·252MiB였고 최고치는 305MiB였다. 소프트웨어 렌더링 환경의 단일 시험이다.

### macOS Apple Silicon 및 Intel

각 아키텍처의 GitHub 호스트에서 Rust 테스트와 링크를 수행했다. 합성 사진 3장이 든 카드가 열렸고 렌더링 결과가 단색이 아님을 확인했다. 시험용 앱 번들과 ZIP을 만들었다. 화면 기록 권한, 실제 창·주 화면 캡처, Retina, Finder 전달은 추가 시험이 필요하다. Developer ID 서명과 Apple 공증을 거치지 않아 공개 파일에서 제외했다.

### 업데이트와 복구

- 두 채널의 버전, ZIP 크기, ZIP과 실행 파일의 SHA-256을 포함한 메타데이터에 기존 배포 키로 서명했다. Windows 실행 파일에는 Authenticode 서명이 없다.
- Windows에서는 서명된 미리보기 4→5와 5→6의 실제 파일을 임시 폴더에서 교체했다. 시작 시간 초과를 모의했을 때 이전 실행 파일과 문서가 복원되고 사용자 파일은 유지됐다.
- 공개 Windows [미리보기 4→5](https://github.com/yono92/snapperdrop/actions/runs/53092852341)와 [미리보기 5→6](https://github.com/yono92/snapperdrop/actions/runs/53093424185)에서 각각 격리된 러너 두 대로 실제 도우미를 실행했다. 정상 ZIP에서는 새 앱, 손상된 ZIP에서는 기존 앱이 첫 카드를 열었다. 네 경우 모두 설치 폴더의 네 파일이 예상한 버전과 일치했고 작업 폴더가 사라졌다. 설정 화면 클릭은 이 시험에 포함되지 않는다.
- Linux는 공개된 이전 버전이 없어 이전 소스 `1ba792f`에서 미리보기 5를 로컬 빌드했다. 실제 도우미가 서명된 미리보기 6을 적용하고 첫 카드를 열었다. 새 앱을 첫 카드가 뜨기 전에 강제 종료한 시험에서는 이전 카드가 열렸다. 두 경로 모두 패키지 파일 전체와 작업 폴더 정리를 확인했다.

## 2026-12-31 · Windows 11 x64 · 0.1.0-preview.5

- [Windows 통합 시험표](../specs/012-windows-integration/results.md)와 미실행 범위를 확인하세요. 데스크톱 검사 105개, 배포 기본 검사 100개가 통과했습니다.
- ZIP 배포와 별도로 MSIX는 로컬 시험 패키지만 만들고 확인했습니다.

## 2026-12-31 · Windows 11 x64 · 0.1.0-preview.4

- 전체 데스크톱 검사 94개 통과. 배포 빌드 검사 90개 통과. 배포 기본 검사에서 제외한 2개도 전체 검사에 포함했다. 한국어와 영어로 자동 확인, 즉시 확인, 받기와 재시작을 합성 클릭했다.
- 별도 테스트 프로그램과 임시 서명 키를 사용해 Windows 프로세스 간 교체를 확인했다. 정상 시작 시 새 실행 파일 및 안내 문서를 확인했고, 시작 직후 종료를 모의했을 때 이전 실행 파일과 문서가 복구되고 재실행된 뒤 작업 폴더가 정리됐다.
- 실제 GitHub 다운로드 경로로 미리보기 3 ZIP을 받아 체크섬을 대조했다. 미리보기 4 배포 파일은 서명 검증, ZIP 해제, 실행 파일 대조와 변조 거부를 확인했다. ZIP SHA-256은 `c7b52d823dbf06c1532f8bd8ddb1c141c69985a9ffae39f98d7fda32aa90d8a0`이다.
- 두 공개 버전 사이의 실제 앱 내 전환은 후속 배포에서 확인해야 한다. 전원 차단 복구, 서로 다른 배율의 화면, 실제 트레이 클릭과 외부 앱 전달은 추가 검증이 필요하다.

## 2026-12-31 · Windows 11 x64 · 0.1.0-preview.3

- `cargo test --locked --all-features -- --include-ignored --test-threads=1`에서 87개 모두 통과했다. 합성 캡처 저장 중과 새 카드가 열리는 중에 보낸 트레이 요청이 카드 준비 후 한 번만 실행되는지 확인했다.
- 한국어와 영어로 접힌 카드의 설정, 펼치기, 펼친 카드의 설정 버튼을 합성 클릭했다. 음수 원점과 150% 배율을 가진 보조 모니터에서 접기·펼치기·설정 전환 시 같은 작업 영역에 배치되는지 좌표를 검증했다.
- 실제 Windows 알림 영역에서의 간헐적 클릭 누락은 직접 재현하지 못했다. 혼합 배율 모니터에서 실사용, 외부 앱 붙여넣기와 파일 드롭 검증은 남아 있다.

## 2026-12-31 · Windows 11 x64 · 영역 선택 부분 갱신

- `cargo test --locked`와 `cargo test --release --locked`에서 각각 80개 통과, 2개 제외. 제외된 검사 중 겹친 합성 창 캡처는 Windows 데스크톱에서 별도로 통과했다. `cargo build --release --locked`도 통과했다.
- [그리기 검사](../src/platform/native/selection/paint.rs)에서 역방향 이동, 폭이나 높이가 0인 선택, 음수 좌표, 두 모니터에 걸친 창의 부분 갱신 결과를 전체 갱신과 픽셀별로 대조했다. [입력 검사](../src/platform/native/selection/motion.rs)에서 마지막 이동, 버튼 해제와 취소 처리를 확인했다.
- 별도 메모리 비트맵 시험에서 선택 끝점을 가로 6픽셀, 세로 4픽셀씩 이동했다. 두 화면 전체 갱신과 변경 영역 갱신에 걸린 시간의 중앙값은 QHD에서 4.077ms와 0.051ms, 4K에서 4.291ms와 0.065ms였다. 각 조건은 384회 측정했고 화면별 64개 위치의 픽셀이 일치했다.
- 초당 약 900건의 합성 이동 입력을 보냈을 때 갱신 요청 간격의 중앙값은 144Hz 화면에서 6.95ms, 60Hz 화면에서 16.67ms였다. 실제 화면 합성 이후의 표시 FPS와 사용자 체감은 미측정이다.

## 2026-12-31 · Windows 11 x64 · 0.1.0-preview.3 후보

- Windows GNU 전체 검사 79개 통과, 릴리스 기본 검사 75개 통과. 두 언어에서 한 장과 2~4장 카드의 ‘+ 캡처 추가’ 버튼이 기존 묶음에 추가하는 요청을 보내는지 검사했다.
- [앱 아이콘](../icons/SnapperDrop.ico)은 16~256픽셀 10가지 크기를 포함한다. ZIP을 풀어 Windows에서 실행 파일의 제품명, 버전과 추출한 아이콘 색상을 검사했다. [Rust 배포 도구](../tools/release/windows/resources.rs)가 이 검사를 반복한다.
- Linux x64와 macOS Apple Silicon 대상의 `cargo check --locked --tests`를 다시 통과했다. 이 검사는 해당 운영체제에서 앱을 실행하지 않는다. Windows MSVC는 미시험이다.
- Microsoft SDK MakeAppx로 로컬 시험용 MSIX를 만들고 압축 해제 후 식별 정보와 파일을 대조했다. 실제 Partner Center 식별자 적용, 설치, 스토어 인증과 배포는 미실행이다.
- GitHub ZIP용 서명 옵션에서 필수 입력 누락과 일치하는 인증서 부재 시 중단되는지 확인했다. 실제 인증서가 없어 서명 및 타임스탬프 성공 경로는 미시험이다. SignTool로 확인한 시험용 EXE는 미서명 상태다. 이전 버전의 수동 검증 항목은 그대로 남아 있다.

## 2026-12-31 · Windows 11 x64 · 0.1.0-preview.2

[English verification summary and release criteria](ROADMAP.md)

- Rust 1.101.0 GNU, w64devkit 2.12.1, Iced 0.14.0. 대화형 Windows 환경에서 `cargo test --locked --all-features -- --include-ignored --test-threads=1`을 실행해 79개 통과, 실패와 제외 각각 0개를 확인했다. 릴리스 기본 시험은 75개 통과, 별도 데스크톱 시험 2개 제외다. 두 집계의 공통 시험은 중복이다.
- 한국어와 영어 카드·설정·트레이 등의 합성 화면, 언어 및 단축키 변경 위치, 저장과 충돌 복구, 전체 삭제 확인을 검사했다. 캡처 도구의 문구 폭과 100·125·150·200% 배율을 확인했다. 격리 데스크톱에서 실패한 합성 창 촬영은 일반 Windows 세션에서 다시 확인했다.
- 한국어 전체 화면 버튼 너비, 설정의 기본값 줄바꿈과 종료 버튼 잘림을 수정했다. 두 언어 모두 언어 선택지 세 곳, 단축키 세 곳과 종료 버튼을 합성 클릭으로 확인했다. Windows에서 두 단축키의 실제 등록·충돌·교체·해제 시험을 통과했다.
- GNU 빌드의 경로를 재매핑하고 심볼을 제거했다. Windows 의존성 218개의 이름과 버전을 이전 미리보기의 고지문과 대조했다. 표준 라이브러리 고지는 현재 도구 모음에서 가져왔다. 압축 해제 후 4개 파일의 해시를 대조했다. 64비트 실행 파일에서 디버그 전용 `--fixtures=1` 인자를 거부했다.
- ZIP SHA-256 `ed1203e18ba0fb4eac672947a1e26610dddfecd8b4de3175a2a855b338932ea2`
- 실행 파일 SHA-256 `c9d51f3a8fd432d5e6064ddb22d07a88d7051c5d85aff73459c6a2879760401c`
- 미확인 범위는 사용자의 실제 창·영역·모니터 선택, 혼합 배율 모니터, 알림 영역 직접 클릭, 다른 앱에 붙여넣기, 탐색기·브라우저 드롭 및 지연 읽기다. macOS와 Linux는 Windows에서 교차 컴파일 검사만 수행했다.

## 011 전환 당시 검증 범위

Rust와 Iced 단일 앱의 빌드, 테스트와 실기기 미확인 항목은 [011 결과](../specs/011-iced-only/results.md)에 기록한다. [캡처](../specs/008-capture-modes/results.md), [카드](../specs/009-capture-card/results.md), [트레이](../specs/010-tray-menu/results.md)의 기존 실측 범위는 유지한다.

<details>
<summary>이전 버전의 설계와 검증 기록</summary>

아래 내용은 [전환 전 소스](https://github.com/yono92/snapperdrop/blob/d7e4d19ab9dab0d0dfbd52e6ececdb76ec536948/docs/VERIFICATION.md) 기준입니다. 현재 빌드와 실행 방법은 [개발 안내](DEVELOPMENT.md)를 참고하세요.


**2026-12-30 · Tauri 정식 설치본 공개 보류**

[Windows Iced 미리보기](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.1)는 설치 없이 실행하는 시험판이다. 최적화 빌드에서 Rust 검사 85개가 통과했다. Windows Graphics Capture 실기기 시험 1개는 미실행이다. ZIP을 풀어서 실행 파일, 안내문과 고지 파일 두 개의 해시를 원본과 대조했다. [트레이 시험 범위](../specs/010-tray-menu/results.md)와 아래의 Tauri 설치본 검증 기록을 구분한다.

Windows 11 x64에서 001~005와 007의 소스, 화면과 모의 시험을 검사했다. Spec Kit 작업 94개 중 74개를 완료했다. 이 수는 작업표에서 표시한 건수다. 설치 가능한 Windows 실행 파일은 아직 없으며 원본 전송·영역 촬영·설치·갱신 실측이 남아 있다. [006 Iced 전환 제안](../specs/006-iced-migration/spec.md)은 별도 검토 대상으로 두고 Rust, Tauri 2, Svelte 5와 TypeScript를 유지했다.

## 확인한 항목

| 항목 | 실행 결과 | 판정 범위 |
| --- | --- | --- |
| Spec Kit | 001~007의 `check_prerequisites.py` 통과, 명세 체크리스트 102개 확인 | 명세·계획·작업·계약 연결. 006은 문서만 확인 |
| Vite | 8.3.5 프로덕션 빌드 통과 | 실제 `src/main.ts`, Svelte 5.46.4와 TypeScript UI를 빌드. 시료와 시험 진입점 분리 |
| 타입 | TypeScript 6.0.3의 strict 검사 통과 | `svelte2tsx` 0.7.68로 변환한 Svelte 템플릿과 앱·시험 TS. 정식 `svelte-check` 명령은 미실행 |
| Vitest | 5.0.5, 20개 파일 104개 통과 | 드래그·재시도·접기·배율·수신, 업데이트 상태·배포 승인, 잠금 파일, 편집 좌표와 합성 PNG를 검사했다. 배포 도구 28개를 포함한다. |
| Svelte 화면 | 메모리 DOM 31개 시나리오 통과 | 기존 15개, 업데이트 7개, 편집 9개. 모의 IPC로 촬영·드래그·취소·갱신·복구·편집·원본 복귀를 확인했다. |
| 편집 수신기 | 가림 5가지와 양방향 합치기 6가지 통과 | Canvas로 만든 합성 PNG를 독립 기준에 대조했다. 가림 안팎과 흰 여백의 1픽셀 오류를 구분했다. 899초 대기는 모의 시계를 사용했다. [007 결과](../specs/007-photo-tools/results.md) |
| 계약·시료 | `scripts/verify-project.mjs`와 `--dist` 통과 | 공통 카드 15개·선택 창 2개·Windows 카드 6개 명령의 선언·권한·호출, 버전, 5개 PNG의 SHA-256, 배포 UI 내용 |
| 업데이트·패키징 | 27개 JS 파일 구문과 수동 워크플로 YAML, 공개 서명 시험값 대조 통과 | 한글과 공백을 포함한 경로에서 검증용 실행 파일 사본 생성과 잘못된 입력·중복 거부를 모의 시험했다. 두 잠금 파일 해시, 생성 시각, 승인 기록과 선별된 네 파일을 대조했다. [005 결과](../specs/005-auto-update/results.md) |
| 패키지 설정 | Windows NSIS, macOS app·DMG, Linux deb·rpm 구성의 스키마 검사 통과 | 공통 설정과 OS별 설정, 기본·서명용 NSIS 훅 병합 결과를 Tauri 2.13.1 공식 스키마에 대조했다. 실제 설치 빌드는 미실행이다. |
| Rust 소스 | 34개 파일의 독립 구문 분석 통과 | `jinx-rust`를 이용한 문법 점검. 타입·수명·링크·플랫폼 API는 컴파일해야 판정 가능 |
| 소스 이관 | ZIP 항목과 원본 대조, 로컬 문서 링크 확인 | 한글·공백 경로에 빌드 입력을 풀어 동일한 격리 의존성으로 다시 빌드했다. Vitest 104개와 메모리 DOM 31개가 재통과했고 배포 UI 파일 4개와 단일 HTML이 원본 빌드와 일치했다. |

로컬 `artifacts/`의 `SnapperDrop-0.1.0-source.zip`과 `SnapperDrop-0.1.0-UI.html`은 각각 소스와 모의 체험 화면이다. 두 파일의 해시는 같은 폴더의 `SHA256SUMS.txt`에 저장했다. 압축본에는 설치 파일, 빌드 캐시, 개인 설정, 서명 자료를 포함하지 않았다. 두 실제 잠금 파일이 준비되면 해당 소스로 별도 후보를 만들어야 한다.

이 환경에서는 일반 npm 설치를 할 수 없었다. 도구에 포함된 Node.js 24.24.0, 로컬 npm 캐시의 무결성을 확인한 패키지, 공식 저장소의 고정 버전 소스(Svelte, Tauri API 2.13.0, Svelte Vite 플러그인 7.4.0 등)를 별도 작업 폴더에서 조합했다. Vite는 native 설정 로더, Vitest는 threads 풀을 사용했다. 해당 임시 의존성은 배포 대상이나 루트 프로젝트의 잠금 파일로 취급하지 않는다.

## 이번 변경 파일

| 범위 | 주요 경로와 역할 |
| --- | --- |
| 앱과 권한 | `src-tauri/Cargo.toml`, `build.rs`, `capabilities/{card,updates}.json`, `update-channels.json`, `src-tauri/src/{lib,commands}.rs`, `src-tauri/src/app/desktop.rs`에서 카드와 Windows 전용 명령을 등록했다. |
| 005 | `src-tauri/src/{domain,app,platform,storage}/update.rs`와 각 시험, `storage/cleanup.rs`, `src/lib/ipc/update.ts`, `src/lib/update/`, `src/lib/desktop/Controls.svelte`에서 조회·선택형 자동 확인·서명 검증·설치 승인·복구를 구현했다. |
| 배포 | `scripts/`의 환경 진단, 패키징, 실행 파일 보관, 채널·후보·실측·승인 검사, `src-tauri/windows/record-app.nsh`, `.github/workflows/update-candidate.yml`, `tests/release/`를 보완했다. |
| 007 | `src-tauri/src/{domain,storage}/composition.rs`와 각 시험, `domain/mod.rs`, `domain/tests.rs`, `storage/mod.rs`, `src/lib/editor/`, `src/lib/{ipc/index,state/session}.ts`에서 도형·편집·보관과 원본 복귀를 구현했다. |
| 화면과 시험 | `src/App.svelte`, `src/lib/{Icon,card/CaptureCard,recent/Recent}.svelte`, `package.json`, `tests/ui/`, `tests/receiver/`, `tests/region/`에 사용자 조작과 모의 검증을 연결했다. |
| 문서 | `README.md`, `docs/`, `specs/005-auto-update/`, `specs/007-photo-tools/`에 계약, 복구 방법, 작업표와 검증 범위를 기록했다. |

## 미완료 근거

- Windows 11 x64 빌드 26300, WebView2 159.0.4402.78과 Git을 확인했다. 시스템 Node 실행기는 nvm 경로에 있지만 npm이 준비되지 않았다. Rust·Cargo·Clippy와 MSVC C++ 빌드 도구, Windows SDK도 확인되지 않았다. `doctor`와 `--checks-only`는 필수 항목 7개에서 중단됐다. Rust 호스트 검사도 이 수에 포함된다.
- 패키지 다운로드가 차단되어 `package-lock.json`과 `src-tauri/Cargo.lock`이 없다. 실제 npm과 Cargo로 해석하기 전까지 예상 값으로 작성하지 않는다.
- 브라우저 프로세스 시작이 접근 제한으로 중단됐다. Playwright의 24가지 크기·테마·장수 조합, 마우스 조작과 실제 HTML 파일 입력은 미실행이다. 메모리 DOM에서는 렌더링 위치와 실제 운영체제 전달을 판정할 수 없다.
- Rust의 시험 함수 71개는 작성되어 있다. 조건부 컴파일되는 시험이 있어 대상별 실행 수는 다르다. `cargo test`, Clippy, 실제 Tauri 실행·설치, 서명과 실기기 시험은 미실행이다.
- 시험·운영 채널은 모두 비어 있다. 승인된 주소와 서명 자료가 없으므로 업데이트는 기본 비활성이다. 외부 업로드, 원격 빌드, 설치 파일 공개를 하지 않았다. 미시험 운영체제를 지원 대상으로 확정하지 않는다.

## 남은 작업

| 기능 | 미완료 ID | 다음 확인 |
| --- | --- | --- |
| [001](../specs/001-native-file-drag/results.md) | T001, T004, T008, T009, T011, T013, T014, T015 | 두 잠금 파일, 저장·보존·묶음 관련 Rust 시험, 실제 수신과 시간차 읽기 |
| [002](../specs/002-region-capture/results.md) | T009 | 영역 경계와 자체 창 혼입, 권한·모니터 변경, 취소·재시도 |
| [003](../specs/003-card-history/results.md) | T008 | 복사, 닫기·호출, 기록 만료와 전달 사본의 정리 |
| [004](../specs/004-desktop-release/results.md) | T011 | 잠금 빌드와 서명, 설치·실행·제거 및 지원 판정 |
| [005](../specs/005-auto-update/tasks.md) | T001, T003, T017, T021, T028, T030, T031 | 도구와 잠금 파일, Rust 시험, 수동 워크플로, 서명한 0.1.0 → 0.1.1 갱신과 899초 첫 읽기 3회 |
| [006](../specs/006-iced-migration/tasks.md) | T001~T030 보류 | 기준판 재현과 성능 비교가 필요한 설계안. 위 작업 집계에서 제외 |
| [007](../specs/007-photo-tools/tasks.md) | T017, T018 | Rust와 브라우저 검사, 설치본으로 결과·원본 수신과 899초 첫 읽기 |

첫 빌드는 [배포 절차](RELEASE.md)에 따라 `npm.cmd run package:windows -- --prepare-locks`로 실행한다. 자동 검사를 통과한 후보에서 실제 수신과 권한 시험을 마친 다음 환경별 결과표를 갱신한다. 설치 후보의 SHA-256이 달라지면 해당 후보 단위로 다시 시험한다.

</details>
