# Portable desktop updates

## Preview 7 development changes

After a successful check, automatic checks wait 24 hours. After a failure, they can retry at the first scheduled check at least one hour later. The app verifies cached release signatures before using the saved timestamp. A damaged cache triggers a fresh check. Manual checks bypass this timer. Test candidates do not use the public update channel.

자동 확인에 성공하면 24시간을 기다립니다. 실패하면 한 시간 이상 지난 뒤 첫 정기 확인 때 다시 시도합니다. 저장한 버전 안내의 서명이 유효하지 않으면 이전 확인 시각을 무시하고 다시 조회합니다. 수동 확인에는 이 대기 시간이 적용되지 않습니다. 로컬 테스트용 패키지에서는 공개 업데이트 채널을 사용하지 않습니다.

## Linux preview and macOS development builds

Preview 6 adds a Linux x64 feed. The macOS feeds are inactive. Test candidates, unpackaged builds and folders with unrecognized files do not opt into the new feeds. Official Unix packages require an intact, user-owned `SnapperDrop.app` or `SnapperDrop` directory, a writable parent, system curl at `/usr/bin/curl` and support for atomic directory exchange. macOS additionally checks the signature and Gatekeeper assessment. Keep personal files outside the application directory.

Daily checks and manual checks request signed JSON from GitHub. Downloads and restart require separate clicks. Checks send no screenshots, file paths, preferences or identifiers. GitHub receives the IP address and normal HTTPS request metadata. Unix uses the settings directory for `updates-<channel>.json`. The helper retains the previous bundle until the new version opens its first card. If automatic recovery fails, quit the app and extract a fresh verified distribution to another directory.

미리보기 6부터 Linux x64 공개판도 업데이트를 확인합니다. 쓰기 가능한 상위 폴더와 `/usr/bin/curl`이 필요합니다. macOS 공개 피드는 아직 없습니다. 테스트용 ZIP과 개발 빌드는 자동 확인을 시작하지 않습니다. 정식 패키지에서는 설정의 매일 자동 확인을 끌 수 있습니다. 다운로드와 설치 후 재시작은 각각 사용자가 선택합니다. 재시작하면 최근 캡처가 비워지므로 필요한 사진을 먼저 저장하세요. 설치 폴더에 개인 파일을 넣지 마세요.

## Windows preview

[한국어](#한국어)

Preview 4 introduces update checks for Windows 11 x64. If you have Preview 3 or earlier, save your captures, quit from the tray and extract the [new ZIP](https://github.com/yono92/snapperdrop/releases) into a new writable folder. Keep the name `SnapperDrop.exe`.

1. Open Settings from the gear or tray. **Check daily** is on by default. Turn it off to stop scheduled checks. **Check for updates** works on demand.
2. When the tray menu shows **Update available**, open Settings and select **Download update**. You can continue to use the app while the ZIP downloads and is verified.
3. Save any images you want to keep. **Install and restart** clears recent items. Your language and shortcuts stay in place.

The app checks a signed release file on GitHub at launch and while running, normally at most once per 24 hours. It records the last attempt and public release metadata in `%LOCALAPPDATA%\SnapperDrop\updates.json`. Preferences are in `settings.json` in the same directory. GitHub receives normal HTTPS requests including your IP address. No screenshot, local path, preferences or device identifier is included. The ZIP is fetched from GitHub Releases only on request.

The updater verifies the release signature and checks both the ZIP and EXE against signed SHA-256 digests. It replaces the executable and recognized companion files in the extracted folder. If the new version fails to open its first card, the helper attempts to restore the previous files and restart the previous app. This does not recover recent captures. An interrupted update can leave a `.snapperdrop-update-*` folder. If the app cannot start, download a fresh ZIP to a new folder and follow the manual steps above. The portable preview has no Authenticode publisher certificate. Store packages do not use the ZIP updater.

## 한국어

미리보기 4부터 Windows 11 x64 ZIP 버전에서 업데이트를 확인할 수 있습니다. 이전 버전이라면 필요한 사진을 저장하고 트레이에서 앱을 종료하세요. [새 ZIP](https://github.com/yono92/snapperdrop/releases)을 쓰기 가능한 새 폴더에 풀고 `SnapperDrop.exe` 이름을 그대로 사용하세요.

1. 톱니바퀴 또는 트레이에서 설정을 여세요. **매일 자동 확인**은 기본으로 켜져 있습니다. 꺼도 **업데이트 확인**을 직접 누를 수 있습니다.
2. 트레이 메뉴에 **새 버전**이 표시되면 설정에서 **업데이트 받기**를 선택하세요. 내려받고 검증하는 동안에도 앱을 쓸 수 있습니다.
3. 필요한 캡처를 먼저 저장하세요. **설치 후 재시작**을 누르면 최근 목록이 비워집니다. 언어와 단축키는 유지됩니다.

실행할 때와 실행 중에 마지막 확인 시각을 읽고 보통 24시간에 한 번 GitHub의 서명된 버전 안내를 조회합니다. 마지막 시도 시각과 공개 버전 정보는 `%LOCALAPPDATA%\SnapperDrop\updates.json`, 설정은 같은 폴더의 `settings.json`에 저장합니다. GitHub는 IP 주소 등 일반적인 HTTPS 요청 정보를 받습니다. 캡처, 로컬 경로, 설정, 기기 식별자는 보내지 않습니다. ZIP은 사용자가 선택할 때 GitHub Releases에서 받습니다.

앱은 안내의 전자서명과 ZIP 및 실행 파일의 SHA-256을 검증하고 실행 파일과 기존 배포 문서를 교체합니다. 새 버전이 첫 카드를 열지 못하면 이전 파일 복구와 재실행을 시도합니다. 최근 캡처는 복원되지 않습니다. 업데이트 도중 전원이 꺼지면 `.snapperdrop-update-*` 폴더가 남을 수 있습니다. 실행이 안 되면 위 절차에 따라 새 폴더에 ZIP을 다시 풀어 주세요. 이 미리보기에는 Windows 게시자 인증서가 없습니다. Store 패키지는 ZIP 업데이트를 사용하지 않습니다.
