# SnapperDrop privacy policy · 개인정보 처리방침

[English](#english) · [한국어](#한국어) · 2027-01-01

## English

SnapperDrop processes screen content on your PC when you start a capture and select a region, window or monitor. The content can include personal information, notifications and parts of a window hidden behind other windows. Press Esc to cancel before capture. You can preview, edit and export images locally. SnapperDrop has no sign-in, advertising, analytics or screenshot upload service. The app does not send captures or preferences to the developer or sell your data.

### Capture tools in Preview 7

Automatic archiving starts off. If enabled, future captures are copied as unencrypted PNGs **before edits** into `Captures` beside the settings file. A GIF recording always writes an unencrypted file there. Clear Recent, masking, expiry, disabling archiving and quitting leave these files in place. Open the captures folder and delete them manually. Review the folder before uninstalling.

Recording starts when you finish selecting a region. Notifications and other content that appear there during the next five seconds (GIF) or six seconds (scrolling) may be included. Esc cancels. A pin shows a preview above other windows. When you choose OCR, the app supplies the last image to a locally installed Tesseract process and copies the result to the system clipboard. Clipboard history and sync settings may retain or share that text. Choosing the separate Wayland system picker can include all displays.

### Local help and diagnostics in Preview 9 test builds

[Help and troubleshooting](SUPPORT.md) stores guide completion and the last acknowledged release in settings. Up to 100 recent operation categories and result codes stay in memory. Exporting writes the reviewed snapshot, app and OS details, installation type, locale and format preferences to an unencrypted JSON file in `Diagnostics` beside settings. Files remain until you remove them. Reports exclude window titles, file paths, raw error text, device names, clipboard contents, key input and media. Opening a GitHub form contacts GitHub through your browser. The app never attaches the report.

### MP4 and WebM recording in development builds

[Recordings and exported clips](RECORDING.md) persist in Captures independently of photo history. The local FFmpeg process receives the selected video and, if enabled, system audio or microphone input. System audio can include unrelated apps. Optional pointer and shortcut effects remain visible in exported pixels. The shortcut feature checks focus and control roles and excludes text fields. On X11 it checks the selected window and AT-SPI metadata before reading a transient pressed-key bitmap. Only supported gestures reach the renderer. It does not store keystrokes. Wayland cropping receives one full monitor from the portal and removes the selected edges in memory before encoding. It does not redact text visible in the recording. File playback uses the OS player, which may retain recent items. Temporary unencrypted video, PCM audio and review files can survive a crash or a failed cleanup.

A separate video-sharing switch allows a local MCP request for the selected range of a visible MP4 or WebM. Confirm the exact content before sending. The client receives a copy as an MP4 or timestamped frames. Sound is excluded unless explicitly included for this clip. Already delivered data cannot be recalled. Neither cancelling nor clearing history removes your saved recordings.

### Optional local MCP integration

In builds with [AI integration](MCP.md), the local listener and both history permissions start off. A local process in your session can request an image while the listener is enabled. SnapperDrop cannot verify the final AI service. Choose **Share once** only for a request you initiated. The previewed PNGs go to that process, which may upload or retain them. Cancelling returns no image. New MCP captures bypass the app’s recent list, clipboard and automatic archive. The operating system or portal can retain separate copies. Copying a connection entry places your executable path on the clipboard.

### Linux preview and macOS development builds

The card asks for a capture mode. Confirming the main display on macOS starts capture immediately. On Wayland the full desktop can include all monitors. A window or region request never falls back to the full desktop. The system picker or desktop portal may retain a separate file under its own policies.

SnapperDrop stores unencrypted transfer PNGs in the system temporary directory under `snapperdrop-<uid>/transfers-v1`. It stores settings in `~/Library/Application Support/SnapperDrop/settings.json` on Mac or `$XDG_CONFIG_HOME/SnapperDrop/settings.json` on Linux (by default `~/.config/SnapperDrop/settings.json`). App cleanup does not remove portal originals, clipboard history or copies held by other applications. The public Linux ZIP checks GitHub daily by default and stores the last check and release metadata in `updates-linux-x64.json` beside the settings file. Turn off **Check daily** in Settings to stop scheduled requests. Test candidates skip update checks.

### Windows storage and controls

The app keeps up to five recent groups of up to five captures each for up to ten minutes after the last capture in each group. Open Recent to review images or choose Clear all and confirm to remove them from history. Quitting also clears the list. Masking changes the exported PNG. The original remains accessible in history until removed or expired.

Temporary PNGs are unencrypted. Other software running as you may read them. The app normally stores them under `%TEMP%\SnapperDrop-006\transfers-v1`. Windows may redirect storage for the Store edition. SnapperDrop keeps file identifiers and cleanup information there. Dropped files remain available for at least 15 minutes for the receiving app. Cleanup can resume on next launch and may take longer after a crash. Modified or locked files may remain.

Language, shortcut, update, Print Screen and tray preferences are stored in `%LOCALAPPDATA%\SnapperDrop\settings.json`. The optional startup shortcut stores the app path and `--startup` in the current user's Startup folder. Turn off startup before moving or removing the app. The app does not record keystrokes or change Windows keyboard settings.

### Sharing

Copy writes an image to the system clipboard. Dragging gives the selected files to the destination you choose. Websites may upload them immediately. Review images before sharing. Clipboard history, sync services and receiving apps can keep their own copies. Clear those separately.

### Updates and removal

The portable Windows app checks GitHub daily by default. You can turn off **Check daily** in Settings. GitHub receives ordinary HTTPS requests including your IP address during checks and downloads. No captures or settings are sent. The last check and public release information are recorded in `updates.json` next to the settings file. [Updates and recovery](UPDATES.md)

Finish pending transfers and save any images you want to keep. Allow the 15-minute grace period to pass and relaunch the app for cleanup. Quit from the tray. Use Windows to remove a Store installation, or delete the extracted folder for a portable copy. Files saved elsewhere and temporary files that could not be cleaned up may remain.

### Questions

[Contact the project on GitHub](https://github.com/yono92/snapperdrop/issues). Issues are public. Leave out private screenshots, clipboard contents, personal information and local paths.

## 한국어

SnapperDrop은 캡처에 포함된 개인정보를 미리보기, 편집, 복사와 파일 전달을 위해 이 PC에서 처리합니다. 앱은 캡처와 설정을 개발자에게 보내지 않으며 개인정보를 판매하지 않습니다. 운영체제별 확인 상태는 [검증 기록](VERIFICATION.md)에 있습니다.

### 미리보기 7의 캡처 도구

기본적으로 자동 보관은 꺼져 있습니다. 켜면 이후에 찍는 **가리기 전 원본**을 설정 파일 옆 `Captures` 폴더에 암호화하지 않은 PNG로 복사합니다. GIF 녹화 파일은 이 설정과 무관하게 같은 폴더에 암호화 없이 저장합니다. 최근 기록 삭제, 가리기, 만료, 보관 해제, 앱 종료 후에도 남습니다. 보관 폴더에서 직접 삭제하고 앱 제거 전에도 확인하세요.

영역 선택 직후 GIF는 5초, 스크롤 캡처는 6초 동안 해당 영역에 표시되는 알림 등 다른 내용도 포함할 수 있습니다. Esc로 취소할 수 있습니다. 고정한 미리보기는 다른 창 위에 보입니다. 문자 인식을 누르면 마지막 사진을 PC에 설치된 Tesseract로 전달하고 결과를 클립보드에 복사합니다. 운영체제 설정에 따라 텍스트가 보관되거나 동기화될 수 있습니다. Wayland에서 별도의 시스템 선택기를 요청하면 모든 모니터가 포함될 수 있습니다.

### 미리보기 9 시험판의 도움말과 진단

첫 안내 완료 여부와 확인한 버전은 설정에 저장됩니다. 최근 작업 종류와 결과 코드 최대 100건은 메모리에만 둡니다. [도움말](SUPPORT.md#한국어)에서 저장을 누르면 검토한 내용과 앱·운영체제 정보, 설치 유형, 언어 및 녹화 설정을 설정 옆 `Diagnostics` 폴더의 암호화되지 않은 JSON 파일로 저장합니다. 직접 삭제하기 전까지 남습니다. 창 제목, 경로, 오류 원문, 장치명, 클립보드 내용, 키 입력, 화면과 음성은 포함하지 않습니다. GitHub 양식을 열면 브라우저가 GitHub에 접속합니다. 진단 보고서가 자동 첨부되지는 않습니다.

### 개발판 MP4·WebM 녹화

[영상과 내보낸 파일](RECORDING.md#한국어)은 사진 기록과 별도로 Captures에 남습니다. 로컬 FFmpeg가 선택한 화면과 사용자가 켠 음원을 처리합니다. 시스템 소리에 다른 앱의 소리가 포함될 수 있습니다. 클릭·커서·단축키 표시를 켜면 그 효과가 영상에 남습니다. 단축키 표시는 포커스와 컨트롤 종류를 확인하고 입력란을 제외합니다. X11에서는 선택한 창과 AT-SPI 정보를 확인한 뒤 현재 눌린 키 상태를 일시적으로 읽습니다. 허용된 조합만 표시하고 키 기록은 저장하지 않습니다. Wayland에서 가장자리를 자르는 경우 포털에서 모니터 한 대의 화면을 받아 인코딩 전에 메모리에서 잘라냅니다. 화면에 보이는 글자는 자동으로 가려지지 않습니다. 기본 재생 앱에서 최근 열어 본 파일을 기억할 수 있습니다. 비정상 종료나 정리 실패 시 암호화되지 않은 임시 영상, PCM 소리, 검토 파일이 남을 수 있습니다.

영상 공유를 별도로 켜면 현재 MP4·WebM에서 고른 구간을 로컬 MCP로 요청할 수 있습니다. 검토 후 승인한 MP4 또는 시각이 표시된 프레임을 보냅니다. 소리는 이번 전송에 직접 포함한 경우만 보냅니다. 받은 앱이 외부 서비스에 전송하거나 저장할 수 있고 이미 전달한 데이터는 회수할 수 없습니다. 공유 취소나 기록 삭제로 영구 저장된 영상은 지워지지 않습니다.

### 선택 기능인 로컬 MCP 연동

[AI 연동](MCP.md#한국어)이 있는 빌드에서는 로컬 연결과 최근 사진·묶음 접근이 기본으로 꺼져 있습니다. 켜면 같은 세션의 로컬 프로세스가 이미지를 요청할 수 있습니다. 최종 수신 서비스를 확인할 수 없으므로 직접 요청한 경우에만 **이번만 전송**을 누르세요. 미리 본 PNG를 요청한 프로세스가 외부로 전송하거나 보관할 수 있습니다. 취소하면 이미지를 보내지 않습니다. 새 MCP 캡처는 앱의 최근 목록, 클립보드와 자동 보관 폴더에 남기지 않습니다. 운영체제와 포털은 별도 사본을 남길 수 있습니다. 연결 설정을 복사하면 실행 파일의 경로가 클립보드에 들어갑니다.

### Linux 공개판과 macOS 개발판

카드에서 촬영 방식을 선택합니다. macOS에서 주 모니터 전체 캡처를 선택하면 즉시 촬영합니다. Wayland 전체 화면에는 모든 모니터가 포함될 수 있습니다. 창이나 영역 요청이 실패해도 전체 화면을 대신 찍지 않습니다. 시스템 선택기나 포털에서 별도 파일을 남길 수 있습니다.

전달용 PNG는 시스템 임시 폴더의 `snapperdrop-<uid>/transfers-v1` 아래에 암호화 없이 보관합니다. 설정 파일은 Mac의 `~/Library/Application Support/SnapperDrop/settings.json`, Linux의 `$XDG_CONFIG_HOME/SnapperDrop/settings.json`(기본값 `~/.config/SnapperDrop/settings.json`)입니다. 앱이 파일을 정리해도 포털에서 만든 원본, 클립보드 기록, 다른 앱의 사본은 남을 수 있습니다. Linux 공개판은 기본적으로 매일 GitHub에 업데이트를 확인하며 마지막 확인 시각과 공개 버전 정보를 설정 파일 옆 `updates-linux-x64.json`에 저장합니다. 자동 확인은 설정에서 끌 수 있습니다. 테스트 후보 패키지는 업데이트를 확인하지 않습니다.

### Windows 촬영과 전달

- 사용자가 직접 캡처를 시작하고 대상을 선택해야 촬영합니다. 기본 모드는 사각형 영역입니다. ‘창’이나 ‘전체 화면’도 선택할 수 있으며, 촬영 전 Esc로 취소할 수 있습니다. ‘+ 캡처 추가’로 촬영할 때도 매번 선택 범위를 확인하세요.
- ‘창’에는 다른 창 뒤에 가려진 내용도 담길 수 있습니다. ‘전체 화면’은 직접 클릭한 모니터 한 대를 찍으므로 알림과 작업 표시줄도 포함될 수 있습니다. 취소하거나 촬영이 지원되지 않으면 다른 범위로 대체하지 않습니다.
- 사진을 끌면 선택한 한 장, ‘모두 끌기’를 끌면 현재 묶음 전체를 PNG 파일로 전달합니다. 폴더나 브라우저가 받은 뒤 파일을 처리하는 방식은 해당 앱과 웹사이트에 따릅니다. 일부 사이트는 첨부 즉시 서버로 업로드할 수 있습니다.
- SnapperDrop에는 계정, 업로드 API, 클립보드 감시, 자동 제출, 분석용 화면 전송 기능이 없습니다. 앱의 ‘복사’를 누르면 선택한 사진 한 장이 클립보드에 기록됩니다. 운영체제의 클립보드 기록·동기화 설정이나 다른 앱이 만든 사본은 SnapperDrop에서 지우지 않습니다.
- 프로그램은 이미지 내용과 파일 경로를 로그에 쓰지 않도록 설계했습니다. 운영체제의 진단 정보나 수신 앱 기록은 별도로 관리됩니다.

### 가리기를 쓰면 원본도 사라지나요?

‘편집 적용’을 누르면 가림 사각형 안의 픽셀을 불투명한 색으로 바꿔 새 PNG를 만듭니다. 편집 도형이나 원본을 결과에 첨부하지 않습니다. 결과를 확인할 때 테두리와 주변 글자까지 가렸는지 확인하세요. 화살표는 설명을 위한 표시입니다.

원본 묶음은 기존 작업의 만료 시점까지 앱에 남습니다. ‘원본으로 되돌리기’에서 확인하면 가린 부분도 다시 볼 수 있습니다. ‘기록 삭제’, 최근 캡처의 ‘모두 지우기’ 또는 앱 종료로 최근 목록에서 결과와 원본을 함께 지울 수 있습니다. 이미 드롭한 원본과 결과는 각각 마지막 드롭부터 15분 동안 수신 앱이 읽을 수 있습니다. 이미 저장·전송·복사한 파일은 가리기를 적용해도 바뀌지 않습니다.

### 저장 위치와 수명

| 저장 대상 | 유지되는 동안 | 끝나는 시점 |
| --- | --- | --- |
| 사진 카드 | 최근 촬영 직후 6초, 조작 중에는 접기 보류 | 닫거나 자동으로 접으면 화면만 숨김 |
| 최근 작업 | 마지막 성공 촬영 후 최대 10분, 최대 다섯 작업에 각 다섯 장 | 만료, 여섯 번째 작업 추가로 인한 밀려남, 기록 삭제 또는 종료 |
| 전달용 PNG | 최근 작업 또는 진행 중인 드래그에 필요할 때 | 다른 참조가 없고 마지막 드롭 후 파일별 15분 유예도 끝나면 정리 |
| 시스템 원본과 사용자가 전달한 사본 | 사용자 및 대상 앱이 관리 | SnapperDrop의 정리 범위 밖 |

이미지는 Windows 임시 폴더의 `SnapperDrop-006\transfers-v1` 아래에 보관합니다. 보통 `%TEMP%\SnapperDrop-006\transfers-v1`입니다. Store 버전은 Windows가 저장 경로를 바꿀 수 있습니다. 원본 크기 PNG는 일반 디스크 파일입니다. 앱에서 별도 암호화를 하지 않으므로 같은 사용자 권한으로 실행되는 다른 프로그램이 읽을 수 있습니다.

화면에 쓰는 축소본은 메모리에서 관리합니다. 작업 목록은 종료할 때 비웁니다. 사용자별 임시 폴더에는 소유권 확인과 정리에 필요한 임의 식별자, 파일 크기·시각 등 확인 정보, 정리 기한이 남을 수 있습니다.

### 닫기, 기록 삭제, 종료의 차이

1. ‘닫기’는 카드를 숨기거나 최소화합니다. 앱 재실행 또는 ‘최근 캡처’로 돌아옵니다.
2. ‘기록 삭제’나 마지막 사진 빼기를 확정하면 화면 목록에서 제거합니다. 이미 전달한 파일은 수신 앱이 늦게 읽을 수 있어 유예가 끝날 때까지 보존할 수 있습니다. 웹사이트에서 첨부를 취소하려면 해당 사이트에서 직접 제거하세요.
3. 앱이 실행 중이면 만료와 전달 파일을 주기적으로 정리합니다. 종료 중에 기한이 지났다면 다음 실행 때 점검합니다. 강제 종료로 전달 시각이 불명확하면 다음 실행부터 15분의 보호 시간을 다시 둡니다. 이전 기록을 화면에 복원하지 않습니다.
4. 다른 프로그램이 수정한 파일, 링크, 알 수 없는 파일, 사용 중이거나 소유권을 확인할 수 없는 파일은 남을 수 있습니다. 파일을 제거해도 사용자가 저장한 사본, 클라우드 휴지통, 백업에서 지워지는 것은 아닙니다.

### 언어 및 단축키

`%LOCALAPPDATA%\SnapperDrop\settings.json`에는 언어, 단축키, 업데이트 자동 확인, Print Screen 사용 여부와 로그인 시 트레이 시작 선택을 저장합니다. 자동 실행은 현재 사용자의 시작프로그램 폴더에 실행 파일 경로와 `--startup`을 담은 `SnapperDrop.lnk`를 사용합니다. 키 입력 이력을 기록하거나 Windows 키보드 설정을 바꾸지 않습니다. 폴더 이동이나 삭제 전에 자동 실행을 해제하세요. 설정 파일 삭제만으로 바로가기가 없어지지는 않습니다.

### 업데이트와 제거

Windows 공개 ZIP 버전은 기본적으로 하루 한 번 GitHub에서 서명된 버전 안내를 확인합니다. 설정의 ‘매일 자동 확인’을 끌 수 있습니다. 직접 확인하거나 업데이트를 받을 때도 GitHub에 IP 주소 등 일반 HTTPS 요청 정보가 전달됩니다. 캡처와 설정은 보내지 않습니다. 확인 시각과 공개 버전 정보는 설정 파일 옆 `updates.json`에 저장합니다. [업데이트와 복구](UPDATES.md#한국어)

Microsoft Store에서 설치했다면 Windows의 앱 관리 기능으로 제거할 수 있습니다. ZIP으로 사용한다면 [GitHub Releases](https://github.com/yono92/snapperdrop/releases)에서 업데이트를 받고, 제거할 때는 앱을 종료한 뒤 압축을 풀었던 폴더를 지우세요.

제거하기 전에 진행 중인 첨부를 마치고 필요한 PNG를 별도 폴더에 보관하세요. 전달한 파일이 있다면 유예 시간이 지난 후 앱을 다시 실행해 정리를 마치세요. 별도 저장한 사진과 정리 조건에 맞지 않는 임시 파일은 남을 수 있습니다.

### 문의

[GitHub 프로젝트 문의](https://github.com/yono92/snapperdrop/issues)는 공개됩니다. 사적인 화면, 클립보드 내용, 개인정보와 로컬 경로는 올리지 마세요.
