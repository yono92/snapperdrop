# Help and troubleshooting for Preview 9

[한국어](#한국어) · [Recording](RECORDING.md) · [Privacy](PRIVACY.md) · [Test status](../specs/020-production-readiness/results.md)

## Start and recover

On an ordinary first launch, choose a language and start a capture or skip the guide. The guide displays your configured capture shortcut. Opening capture directly, launching at sign-in and starting MCP bypass the guide. From the main card or Settings, use **F1** to open Help. Use Tab and Shift+Tab to move through supported actions, Enter or Space to activate the focused action and Esc to leave a help panel. The focus indicator shows the action and position.

- If capture is denied, check the OS setting for the feature, then retry from the card. Windows shortcut conflicts can be resolved in Settings. On macOS allow screen recording for the app and restart it if required. On Wayland use the system picker again. Leave optional audio and input effects off until you need them.
- If the settings file is unreadable, the app uses defaults and refuses to replace that file. Quit, back up the file and restore a known good copy. See [storage locations](PRIVACY.md).
- Open the release notes in Help to see the installed version offline. A verified update offer can link to the proposed version. Only the installed version is acknowledged. Changing language updates the in-app text.

## Recover space safely

**Storage** shows saved files, available space, protected transfer PNGs and expired candidates. Review the count or size before confirming. The app checks ownership, session locks, file identity and deadlines again. Changed or held files are skipped. A PNG used for a drop remains protected for at least 15 minutes. An unavailable measurement is shown as a dash.

Saved captures, recordings, exports, diagnostic reports and crash remnants outside the recognized transfer folders are excluded from removal. Use the captures folder to review saved media yourself. Back up anything you need before deleting it.

## Report a problem

Open the diagnostic report in Help. Review the JSON and choose **Save reviewed report** to write a new file under `Diagnostics` beside settings. Going back without saving discards the preview. Open the folder to inspect or delete saved copies. The report contains up to 100 recent results from the running app. Saving does not transmit anything.

Use the separate bug or feature links to open GitHub. These forms are public. Share only synthetic examples. Attachments are optional. New templates appear when the repository's default branch contains them.

## Change installation

Quit first and back up settings and saved work. For ZIP, extract into a separate folder and keep the old folder for rollback. On Linux, replace an AppImage as one file or manage the DEB with the package manager. Keep the previous package to reinstall if needed. The ZIP updater is disabled for AppImage, DEB and test candidates. Use Microsoft Store for Store installations. The local-test MSIX is unsigned and has a test identity.

## 한국어

### 처음 실행하거나 문제가 생겼을 때

일반 실행에서 처음 안내가 나타나면 언어를 고르고 캡처를 시작하거나 건너뛸 수 있습니다. 현재 지정한 캡처 단축키도 확인할 수 있습니다. 바로 캡처, 로그인 시 실행, MCP 실행에서는 안내를 띄우지 않습니다. 기본 카드나 설정에서 **F1**로 도움말을 다시 여세요. 지원되는 동작은 Tab·Shift+Tab으로 이동하고 Enter나 Space로 실행합니다. 도움말에서 Esc를 누르면 이전 화면으로 이동합니다.

- 캡처가 거부되면 해당 권한을 확인한 뒤 카드에서 다시 시도하세요. Windows 단축키 충돌은 설정에서 해결할 수 있습니다. Mac에서는 화면 기록 권한을 허용하고 필요하면 재시작하세요. Wayland에서는 시스템 선택기를 다시 여세요. 소리와 입력 효과는 필요할 때 직접 켜세요.
- 설정 파일이 손상되면 앱은 기본값으로 실행하고 원본을 덮어쓰지 않습니다. 앱을 종료하고 원본을 백업한 뒤 정상 파일로 복구하세요. [저장 위치](PRIVACY.md#한국어)에서 경로를 확인할 수 있습니다.
- 도움말의 **업데이트 내역**은 설치한 버전의 요약을 오프라인에서도 보여줍니다. 검증된 업데이트가 있으면 설치 전에 대상 버전의 변경 내역을 열 수 있습니다.

### 저장 공간과 진단

**저장 공간**에서 보관한 파일과 여유 공간, 보호 중인 PNG, 정리 가능한 용량을 확인하세요. 정리를 누르면 소유권과 잠금, 파일 일치 여부와 유예 기한을 다시 검사합니다. 드롭 후 최소 15분 동안은 PNG를 보호합니다. 측정할 수 없는 값은 대시로 표시합니다. 직접 저장한 사진·녹화·내보내기 파일, 진단 보고서와 소유 여부를 확인할 수 없는 파일은 정리 대상에서 제외합니다.

도움말에서 **진단 보고서**를 검토하고 저장하면 설정 옆 `Diagnostics`에 JSON 파일이 생성됩니다. 검토 중 뒤로 가면 파일을 만들지 않습니다. 현재 실행에서 발생한 최근 동작 결과를 최대 100건 담습니다. 저장한 보고서는 직접 삭제할 수 있습니다. GitHub 신고와 제안 양식은 공개됩니다. 가상 예시를 사용하고 개인 정보는 제외하세요. 파일 첨부와 제출은 직접 선택합니다. 새 양식은 기본 브랜치에 반영된 뒤 적용됩니다.

### 교체와 복구

앱을 종료하고 필요한 자료와 설정을 백업하세요. ZIP은 새 폴더에 풀고 이전 폴더를 보관하세요. AppImage는 파일을 교체하고 DEB는 패키지 관리자로 갱신합니다. 문제가 있으면 보관한 이전 버전으로 복구하세요. AppImage·DEB·시험 후보에서는 ZIP 자동 교체가 꺼져 있습니다. Store 설치본은 Store로 갱신하세요. 로컬 시험용 MSIX는 서명되지 않았으며 별도 시험 ID를 사용합니다.
