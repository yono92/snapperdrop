# SnapperDrop user guide

[English README](../README.md) · [한국어 사용법](../README.ko.md) · [Privacy policy](PRIVACY.md#english) · [한국어 개인정보 처리방침](PRIVACY.md#한국어)

## Capture tools

Open **… → Capture tools** on the card in Preview 7. For optional AI sharing, see [MCP setup](MCP.md).

| Tool | How to use it |
| --- | --- |
| Pin | Pin the last image as a movable, always-on-top preview. Close with × or Esc. A new capture, a change to the group or its expiry removes the pin. |
| Extract text | Copy text from the last image with a local Tesseract installation and English or Korean language data. Check the result before pasting it. |
| Join | Add overlapping images of the same width in top-to-bottom order. Leave at least 16 identical pixel rows between successive views. A successful join creates a new group. |
| Scrolling capture | On Windows or Linux X11, select only the scrolling content and scroll down slowly for six seconds. Exclude fixed headers, scrollbars and animation. Ambiguous overlaps cancel the join. |
| Record GIF | On Windows or Linux X11, drag a region to start a five-second silent recording. Esc cancels. The result is saved in Captures at up to 1280 × 720, about eight frames per second. |
| Keep future originals | Off by default. Turn on to keep each new PNG before editing. Open the captures folder to review and delete saved files. Clearing Recent has no effect on this folder. |

Tesseract is optional and is not bundled. The Windows build looks for `%ProgramFiles%\Tesseract-OCR\tesseract.exe`. Unix builds check `/usr/bin`, `/opt/homebrew/bin` and `/usr/local/bin`. Install `kor` or `eng` language data or both. On Wayland, **System picker** allows the desktop to choose the target and can include all screens. Area and window requests still need explicit portal support.

### 캡처 도구

미리보기 7의 카드에서 **… → 캡처 도구**를 여세요. AI 앱에 사진을 공유하려면 [MCP 연결 방법](MCP.md#한국어)을 확인하세요.

- 마지막 사진을 작은 미리보기 창으로 고정할 수 있습니다. 새 캡처를 시작하거나 해당 묶음을 수정·삭제하면 고정이 풀립니다. 만료되거나 Esc를 눌러도 닫힙니다.
- 문자 인식은 위 경로에 설치한 Tesseract와 한국어 또는 영어 언어 데이터를 사용합니다. 인식된 텍스트는 클립보드로 복사됩니다.
- Windows와 Linux X11에서는 머리글과 스크롤 막대를 뺀 영역을 드래그한 다음 6초 동안 아래로 천천히 내리세요. 모든 플랫폼에서 같은 폭의 사진을 위부터 순서대로 묶어 이어 붙일 수도 있습니다. 연속된 사진 사이에 최소 16줄의 동일한 픽셀이 필요합니다. 겹치는 위치가 모호하면 중단합니다.
- Windows와 Linux X11의 GIF 녹화는 영역을 선택하면 바로 시작합니다. 5초간 소리 없이 초당 약 8장, 최대 1280 × 720으로 저장합니다. 녹화와 스크롤 캡처는 Esc로 취소합니다.
- 원본 자동 보관은 기본 꺼짐입니다. 켜면 이후 촬영한 편집 전 PNG가 저장됩니다. GIF는 이 설정과 관계없이 저장됩니다. 두 종류 모두 최근 기록을 지워도 남습니다. **보관 폴더 열기**에서 직접 삭제하세요.
- Wayland에서 **시스템 선택기**를 직접 누르면 데스크톱이 지원하는 선택기를 요청합니다. 전체 화면이 포함될 수 있습니다. 영역·창 버튼은 해당 모드를 지원하는 포털에서만 작동합니다.

## Choosing a capture on Windows

Use the tray’s **New capture** command or your capture shortcut. Press 1 and drag within one display, press 2 and click a window, or press 3 and click the monitor to capture. **Tab** toggles the toolbar. **Esc** cancels. A window capture can include content hidden behind another window. A monitor capture can include notifications.

Choose **+ Add capture** to take another screenshot in the same group. **New capture** starts a separate group. Drag one thumbnail for one PNG or drag the group handle for all images in order. File acceptance depends on the destination. If a site rejects the drop, try a folder first, then select the saved file from the site's file chooser.

## Linux x64

Extract the [Linux preview](https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Linux-x64.zip) into a writable folder. Open a terminal there and run `./SnapperDrop/snapperdrop --recent`. Keep the extracted directory intact. Run the same command to reopen a hidden card if your desktop has no status icon. The binary requires glibc 2.35 or newer and a graphical session. We tested on Ubuntu 22.04 with isolated X11 displays. On Wayland, the system picker requires Screenshot portal v2 or newer. Specific capture modes require v3 and support for the selected mode. Install `wl-clipboard` for Wayland copy. [Updates and recovery](UPDATES.md)

[Linux 실험판](https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Linux-x64.zip)을 쓰기 가능한 폴더에 풀고 그 위치에서 `./SnapperDrop/snapperdrop --recent`를 실행하세요. 트레이에 아이콘이 안 보이면 같은 명령으로 카드를 다시 열 수 있습니다. 압축을 푼 폴더 이름과 내용은 유지하세요. glibc 2.35 이상과 그래픽 세션이 필요합니다. Ubuntu 22.04의 격리된 X11 환경에서 확인했습니다. Wayland 시스템 선택기는 Screenshot 포털 v2 이상에서 요청할 수 있습니다. 개별 캡처 방식은 해당 방식을 지원하는 v3 이상이 필요합니다. 복사에는 `wl-clipboard`가 필요합니다.

## Linux preview and macOS development builds

Choose **New capture** on an empty card or in the **…** menu. Use **Add capture** to keep the current group. Pick a mode each time. The capture shortcut and system menu still start an area selection. Back or Esc leaves the mode chooser without taking a screenshot.

| System | Window | Full screen |
| --- | --- | --- |
| macOS | Allow Screen Recording, then use the system window picker. | **Capture entire main display** captures the main display immediately. |
| Linux X11 | Click a visible top-level window. Keep it unobstructed. | Click the monitor you want to capture. |
| Linux Wayland | Select a window in the desktop portal. | **Capture entire desktop** can include every display. Close sensitive content first. |

Wayland needs a Screenshot portal that advertises the selected mode. A missing mode or a declined request leaves the existing group intact. If the system menu is missing, launch the app again to reopen the card. The public Linux ZIP checks for updates. Test candidates skip update checks.

### Linux와 macOS에서 캡처하기

빈 카드나 **… → 새 캡처**에서 촬영 방식을 고르세요. **캡처 추가**로 찍으면 같은 묶음에 들어갑니다. 단축키와 시스템 메뉴는 영역 선택으로 시작합니다.

- macOS에서 **창**은 시스템 선택기를 엽니다. **주 모니터 전체 캡처**는 버튼을 누르는 즉시 주 모니터를 찍습니다.
- X11에서는 가리지 않은 창 또는 모니터 한 대를 클릭하세요. Wayland의 전체 화면에는 모든 모니터가 포함될 수 있습니다.
- Wayland 포털이 선택한 방식을 지원하지 않거나 요청을 취소하면 기존 사진이 유지됩니다. 트레이가 보이지 않으면 앱을 다시 실행하세요.

## Editing

Press **E** on a card or click **Edit**. Use **M** to mask pixels and **A** for an arrow. Drag with the mouse, or move with the arrow keys and press Enter at each endpoint. Hold Shift to move ten pixels at a time. Use Ctrl + Z to undo, Ctrl + Y to redo and Ctrl + Enter to apply.

In a group, select an image by number or choose **Across** (H) or **Down** (V) to join them. Changing the image or layout clears the marks. You can add up to 32 marks. After applying, the card shares only the result. **Restore original** discards the result and reveals any masked details.

## Shortcuts

Click the key combination in **Settings** and press a replacement. Click **Reset** next to a changed key to restore it. Shortcuts must be different.

| Scope | Accepted combinations |
| --- | --- |
| New capture and Recent, global | Ctrl + Shift, Alt + Shift, Ctrl + Alt or all three, with a letter A–Z or number 0–9 |
| Copy, main card only | Ctrl or Alt, optionally combined with each other and Shift, with a letter or digit |
| All three actions | Ctrl or Alt, optionally with each other and Shift, plus F1–F11. Alt + F4 is excluded |

Windows or another app may reserve a combination. A **!** means a global key is unavailable. Click it to pick a different one. Windows may intercept a combination before SnapperDrop sees it. Press Esc or click away to cancel. The tray remains available if a shortcut fails. Choosing a language or shortcut writes only preferences to `%LOCALAPPDATA%\SnapperDrop\settings.json`. If saving fails, the change applies for this session.

## Storage and privacy

The portable app checks GitHub daily by default. Turn off **Check daily** in Settings to stop scheduled checks. GitHub receives ordinary HTTPS requests including your IP address, without screenshots or settings. The last attempt and public release metadata are kept in `updates.json` next to your settings. [Updates and recovery](UPDATES.md)

SnapperDrop has no account, upload service or clipboard monitor. A website can start uploading as soon as you drop a file. The Copy command writes an image to the system clipboard. Other apps and operating system clipboard history or sync may retain copies.

Originals and edited PNGs are regular, unencrypted files under `%TEMP%\SnapperDrop-006\transfers-v1`. Other programs running as the same user may read them. Masked pixels are replaced in the exported result. The original remains in local history until the group expires, is removed or the app quits.

- Up to five groups of five shots are kept for ten minutes from each group's last successful capture. Open the clock menu and choose **Clear all**, then confirm to empty the history.
- A successful drop protects the corresponding temporary files for 15 minutes to allow delayed reads. Clearing history does not revoke a drop or clear other copies.
- If the app quits, cleanup can continue on the next launch. After a crash a new grace period may apply. Modified or unrecognized files may remain. Removal is not secure erasure.

## Recovery and removal

In Settings → Windows integration, turn off Print Screen and Start at sign-in separately. Restore the Windows keyboard option yourself if you changed it. The portable edition creates a per-user shortcut containing the executable path and `--startup`. Turn off startup before moving or deleting the folder. To inspect a leftover link, use Win + R → `shell:startup`. Remove only a SnapperDrop.lnk that points to your old copy and has that argument. Deleting preferences does not remove the link. The app does not log keyboard input.

If the card is hidden, use the tray or launch SnapperDrop again. If another version opens, save your images and quit the old version from the tray first. To reset all preferences, quit and rename the settings file. The next launch uses defaults.

Finish pending transfers before quitting. Allow the grace period to pass and launch once more for cleanup. Quit, then remove the extracted folder. Remove the settings file separately if desired. Saved images and copies held by other apps remain.

For problems, [open an issue](https://github.com/yono92/snapperdrop/issues) with your app version, Windows build, display scale, language, action and reproduction steps. Omit personal screenshots, file paths and clipboard contents.
