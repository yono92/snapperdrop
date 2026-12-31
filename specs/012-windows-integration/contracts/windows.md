# 012 · Windows 입력과 실행 계약

[명세](../spec.md) · [상태](../data-model.md) · [기존 실행 계약](../../011-iced-only/contracts/launch.md)

## 실행 요청

| 입력 | 앱이 꺼져 있을 때 | 같은 세션에 앱이 있을 때 |
| --- | --- | --- |
| 인자 없이 직접 실행 또는 `--recent` | 기본 카드 열기 | 기존 프로세스에 최근 캡처 요청 전달 |
| `--capture` | 새 캡처 선택기 열기 | 기존 프로세스에 새 캡처 전달 |
| ZIP의 단독 `--startup` 또는 MSIX의 확인된 시작 작업 | 트레이와 키를 등록하고 로그인 표시 설정 적용 | 창·포커스·현재 작업을 바꾸지 않고 새 프로세스 종료 |
| ZIP 업데이트 후 `--recent` | 첫 카드를 열고 기존 갱신 확인 절차 실행 | 로그인 요청과 섞지 않고 기존 갱신 실패 처리 유지 |

- 로그인 시작은 실행 사유다. 사용자 동작인 `Capture`와 `Recent`를 전달하는 메시지에 추가하지 않는다. `--startup` 자체로 시작 항목을 만들거나 변경하지 않는다.
- ZIP의 `--startup`에는 다른 인자, 경로, URI를 허용하지 않는다. 기존 디버그 시료 및 업데이트 보조 프로세스의 입력 계약을 유지한다. MSIX에서는 확인된 시작 작업에만 로그인 설정을 적용한다.
- 트레이 시작 중에는 카드를 만들었다 숨기지 않는다. 트레이 등록이 늦으면 기존 2초 재시도를 유지한다. 시작 후 10초 동안 트레이와 최근 캡처 단축키를 모두 사용할 수 없으면 유휴 상태에서 설정을 한 번 연다. 그 전에 사용자가 카드를 열거나 촬영을 시작했다면 뒤늦게 포커스를 가져오지 않는다.

## 단독 Print Screen

| 당시 상태 | 처리 |
| --- | --- |
| 앱 종료, 옵션 꺼짐 또는 미등록 | SnapperDrop에서 처리하지 않는다. 이 키만으로 종료된 앱을 시작하지 않는다. |
| 트레이 대기, 기본·접힌 카드, 최근 목록 | 기존 새 캡처 경로를 이용한다. 카드가 닫힌 후 영역 선택기를 한 번 연다. |
| 트레이 메뉴 열림 | [메뉴 계약](../../010-tray-menu/contracts/menu.md)에 따라 메뉴가 닫힌 후 한 번 실행한다. |
| 키 설정 기록, Windows 통합 설정 조작, 편집 또는 확인 대화상자 | 키를 저장하거나 촬영하지 않는다. 현재 화면과 초안을 보존한다. |
| 선택, 촬영 처리, 파일 드래그, 설치 확정, 종료 중 | 무시하고 나중에 실행할 요청을 남기지 않는다. |
| 키를 누른 채 유지 | 손을 떼고 다시 누르기 전까지 새 요청을 만들지 않는다. |

단독 키 이벤트를 일반 캡처 단축키로 변환하기 전에 입력 출처와 위 상태를 확인한다. 기존 단축키 기록기가 현재 캡처 조합을 잘못 저장하지 않게 한다. 활성화된 키만 트레이의 새 캡처 도움말에 표시한다.

## 설정 이동과 복구 문구

| 조건 | 한국어 | English |
| --- | --- | --- |
| 키 등록 성공 | 등록됨. 다른 앱에서 Print Screen을 눌러 확인하세요. | Registered. Try Print Screen in another app. |
| 충돌 또는 등록 실패 | Print Screen을 등록하지 못했습니다. Windows 키보드 설정이나 다른 캡처 앱을 확인한 뒤 다시 시도하세요. | Couldn’t register Print Screen. Check Windows keyboard settings and other capture apps, then try again. |
| Windows 캡처 도구가 열림 | Windows 키보드 설정에서 Print Screen으로 화면 캡처를 여는 옵션을 끄고 다시 시도하세요. | In Windows keyboard settings, turn off the option to open screen capture with Print Screen and try again. |
| Windows에서 자동 실행 중지 | Windows에서 시작 앱을 껐습니다. 시작 앱 설정에서 다시 켤 수 있습니다. | Windows has turned off startup for this app. You can turn it back on in Startup apps. |
| 정책 적용 | 조직에서 이 설정을 관리합니다. | Your organization manages this setting. |
| 재시도와 취소 | 다시 시도 · 끄기 · 뒤로 | Retry · Turn off · Back |

앱은 다른 프로그램이 열리는지 감시하지 않는다. Windows 캡처 도구 관련 도움말은 사용자가 직접 열어 볼 수 있다. `ms-settings:easeofaccess-keyboard`와 `ms-settings:startupapps`가 열리지 않으면 각각 **설정 → 접근성 → 키보드**와 **설정 → 앱 → 시작 프로그램** 경로를 보여 준다.
