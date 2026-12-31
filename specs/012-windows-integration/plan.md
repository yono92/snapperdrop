# 012 · Windows 통합 구현 계획

[기능 명세](spec.md) · [상태](data-model.md) · [실행 계약](contracts/windows.md) · [작업과 검증](tasks.md)

## 1. 추가 캡처 키

[Windows 메시지 루프](../../src/platform/native/desktop.rs)에서 새 캡처와 최근 캡처의 등록·교체에 쓰는 ID 1~4와 별도로 Print Screen용 ID를 둔다. [가상 키](https://learn.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes) `VK_SNAPSHOT`을 보조 키 없이 `MOD_NOREPEAT`와 함께 등록한다. 등록·해제·종료 처리는 창 소유 스레드에 둔다. 일반 [단축키 검증](../../src/preferences.rs)과 [기록기](../../src/iced_ui/shortcuts.rs)의 허용 범위는 유지한다.

Windows는 일부 기본 키의 전경 동작과 전역 등록을 다르게 처리할 수 있다. [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) 성공은 등록 사실만 나타낸다. 다른 앱에서 눌렀을 때 Windows 캡처 도구가 계속 열릴 경우에도 안내와 재시도를 사용할 수 있어야 한다. [Windows 키보드 설정](https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows)을 여는 경로를 제공한다. 키보드 후크, 키 입력 수집, 레지스트리를 통한 시스템 설정 변경은 사용하지 않는다.

## 2. 자동 실행

Windows 플랫폼 어댑터에서 패키지 ID를 조회한다. [기존 ZIP 판별 코드](../../src/updates/mod.rs)와 판정 기준을 맞추되 조회 오류는 별도 상태로 둔다. 오류 시 다른 배포 방식으로 등록하지 않는다.

| 배포판 | 등록 및 조회 | 해제와 복구 |
| --- | --- | --- |
| Store MSIX | [매니페스트](../../packaging/windows/AppxManifest.xml)에 `windows.startupTask` 한 개를 선언한다. 고정 TaskId는 `SnapperDrop.Startup`, 초기값은 `Enabled="false"`다. 사용자 조작에서만 [StartupTask](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptask?view=winrt-26100)를 요청하고 결과를 다시 읽는다. | 같은 작업만 해제한다. [사용자 중지 및 정책 상태](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptaskstate?view=winrt-26100)를 구분한다. 패키지 갱신 시 TaskId를 유지하고 제거 시 등록이 남지 않는지 확인한다. |
| 휴대용 ZIP | 현재 사용자의 [시작프로그램 폴더](https://support.microsoft.com/en-us/windows/experience/startup-boot/configure-startup-applications-in-windows)에 현재 실행 파일을 대상으로 하는 `SnapperDrop.lnk` 하나를 만든다. 실행 파일 경로와 인자 `--startup`을 분리해 저장한다. | 소유 표식, 대상과 인자가 모두 일치할 때만 제거한다. 같은 이름의 다른 바로가기나 옛 경로는 덮어쓰지 않는다. 누락·이동 시 기존 항목을 확인하는 방법과 다시 등록하는 방법을 안내한다. |

MSIX는 프로세스 진입 시 [활성화 정보](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.appinstance.getactivatedeventargs?view=winrt-26100)를 한 번 읽고 [작업 ID](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.activation.startuptaskactivatedeventargs?view=winrt-26100)를 대조한다. 실제 패키지에서 로그인 실행과 직접 실행이 구별되는지 먼저 검증한다. 구별할 수 없는 패키지에서는 해당 기능 출시를 보류한다. 로그인 시각이나 프로세스 이름으로 추측하지 않는다.

ZIP에서 바로가기 존재만 확인했으면 **등록됨**으로만 표시한다. Windows가 해당 항목을 실행할지는 시작 앱 설정에서 확인하도록 안내한다. 자동으로 삭제 후 다시 만드는 방식으로 사용자 중지를 되돌리지 않는다. ZIP 삭제는 앱에서 감지할 수 없으므로 잔여 바로가기의 수동 정리 방법을 배포 안내에 포함한다.

## 3. 설정과 실행

- [카드](../../src/iced_ui/card.rs)의 설정에 Windows 전용 진입점을 두고 새 하위 화면의 크기와 스크롤을 작업 영역에 맞춘다. [번역](../../src/i18n.rs)과 상태 문구를 함께 갱신한다. Windows 설정은 [공식 설정 URI](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-settings) 두 개만 연다. 실패하면 메뉴 경로를 표시한다.
- [실행 인자](../../src/domain/launch.rs)와 [앱 초기화](../../src/iced_ui/mod.rs)에서 로그인 시작을 구별한다. 이미 실행 중이면 로그인 요청을 최근 캡처 요청으로 전달하지 않는다. 두 배포판이 동시에 실행돼도 기존 세션 잠금을 공유하고 다른 배포판의 등록을 변경하지 않는다.
- [ZIP 업데이트](../../docs/UPDATES.md)는 기존 `--recent` 재시작과 첫 카드 준비 확인을 유지한다. 로그인 시 트레이 시작을 업데이트 성공 신호로 사용하지 않는다. 기존 자동 확인 설정과 주기를 유지하고 Windows 통합을 위한 통신은 추가하지 않는다.

## 4. 기본 앱 지정 조사

[캡처 도구 호출 규약](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-snipping-tool)은 호출 앱의 사용법을 설명한다. 이 문서만으로 타사 앱이 `ms-screenclip`을 처리하거나 Windows 단축키를 대체할 수 있다고 판단하지 않는다.

별도 시험 환경에서 지원되는 등록 방식과 Store 배포 가능 여부를 먼저 확인한다. [기본 앱 설정](https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings)에서 사용자가 직접 선택하고 복원할 수 있는지, 앱 종료·실행 중에 각각 한 번만 열리는지, 다른 호출 앱과 녹화가 정상인지 빌드와 배포판별로 확인한다. 기존 연결 강제 변경, 외부 URI를 통한 자동 촬영·파일 전송은 제외한다. 결과와 별도 입력 계약을 검토하기 전까지 P1에는 프로토콜 등록을 넣지 않는다.

## 공통 원칙과 복귀

| [원칙](../../docs/PRINCIPLES.md) | 검토할 내용 |
| --- | --- |
| I. 선택 범위 | 로그인은 촬영하지 않는다. 키는 선택기를 열고 사용자가 확정한다. |
| II. 한 장과 묶음 | 새 캡처와 추가 캡처를 구분하고 취소 시 현재 묶음을 보존한다. |
| III. Rust 상태 관리 | 등록 결과는 Windows 어댑터가 전달한다. 캡처 내용, 입력 이력, 창 제목과 파일 경로를 로그에 기록하지 않는다. |
| IV. 복구와 정리 | 이전 버전으로 돌아가기 전에 추가 키와 자동 실행을 해제한다. 사용자가 바꾼 Windows 키보드 설정은 직접 복귀할 수 있게 안내한다. |
| V. 환경별 증거 | MSIX와 ZIP을 각각 설치·실행해 시험한다. 자동 검사는 실제 로그인과 다른 앱에서의 키 동작을 증명하지 않는다. |
