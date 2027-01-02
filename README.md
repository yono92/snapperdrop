<p align="center">
  <b>English</b> &nbsp;·&nbsp; <a href="README.ko.md">한국어</a>
</p>

<h1 align="center">
  <img src="assets/banner.svg" alt="SnapperDrop" width="100%">
</h1>

<p align="center">
  <strong>Drag screenshots straight into a folder or web app.</strong><br>
  Capture a region, a window, or one monitor. Drop up to five PNGs at once.
</p>

<p align="center">
  <a href="https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Windows-x64.zip"><img src="assets/download-en.svg" width="332" alt="Download Preview 7 for Windows 11 x64 (ZIP)"></a>
</p>

<p align="center">
  <a href="https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.7/SnapperDrop-Linux-x64.zip">Linux x64 ZIP (experimental)</a> &nbsp;·&nbsp;
  <a href="docs/GUIDE.md#linux-x64">Linux setup</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.7">Preview 7 · SHA-256</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/releases">All releases</a> &nbsp;·&nbsp;
  <a href="docs/GUIDE.md">User guide</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/issues/new/choose">Report a bug</a>
</p>

<p align="center">
  <img src="assets/card-en.png" width="348" alt="A single capture with Copy, Edit and Add capture controls">
  &nbsp;
  <img src="assets/group-en.png" width="348" alt="Three screenshots with a Drag all 3 handle">
</p>

## Take your first screenshot on Windows

1. Extract the ZIP and run **SnapperDrop.exe**. No installation is required.
2. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F9</kbd> and drag a rectangle. To pick a window, press <kbd>2</kbd>. For an entire monitor, press <kbd>3</kbd>.
3. Drag the image from the card into a folder or file drop area. For several images, choose **＋ Add capture** and drag the **Drag all** handle.

## Windows controls

| Action | Default control |
| --- | --- |
| Start a capture | Ctrl + Shift + F9, even while another app is active |
| Choose a mode | 1 for area, 2 for window, 3 for screen, Esc to cancel |
| Open the latest capture | Ctrl + Shift + F10 anywhere |
| Copy the last image on the active card | Ctrl + C while the main card has focus |
| Copy a specific image | Click **Copy** below it |
| Collect and share several images | **＋ Add capture** adds to the current group. **New capture** starts another. |
| Mask details, draw arrows or join images | **Edit** or **Edit & join**, then apply |
| Browse or clear recent captures | Clock icon or R on the card, then **Clear all** to remove every entry |
| Quit | Click the system tray icon and choose **Quit** |

### Language and shortcuts

Click the gear on the card, even when it is collapsed, or choose **Settings** from the tray. Press **Ctrl + Shift + F10** to reopen a hidden card. **System** uses Korean on Korean-language Windows and English otherwise. Choose **한국어** or **English** to switch immediately.

Click a shortcut and press the new combination. Press Esc to cancel or **Reset** to restore a default. Try Ctrl + Shift with A–Z, 0–9 or F1–F11. A **!** means Windows could not register that shortcut. If reassignment fails, the previous working key stays active. [Full key rules and troubleshooting](docs/GUIDE.md)

<details>
<summary>Show language and shortcut settings</summary>
<p align="center"><img src="assets/settings-en.png" width="360" alt="Settings in English"></p>
</details>

### Windows integration

Open **Settings → Windows integration** from the card or tray. Both features are opt-in.

- **Use Print Screen to capture** adds an extra key while SnapperDrop runs. Test it in another app. If Snipping Tool opens, use **Open Windows keyboard settings**, turn off its Print Screen option and choose **Retry** in SnapperDrop.
- **Start at sign-in** starts in the tray by default. Select **Tray** to switch to the card. Use **Open Startup apps** to check whether Windows permits startup.
- Turn off startup before moving or deleting the folder. If an old shortcut remains, press Win + R and enter `shell:startup` to inspect the target and arguments. [Recovery](docs/GUIDE.md#recovery-and-removal)

![Windows integration settings](assets/windows-en.png)

### Capture tools

Choose **… → Capture tools** to pin the last image, join overlapping captures or copy text using local Tesseract. Windows and Linux X11 also support a five-second GIF and a six-second scrolling capture. [Instructions and OCR requirements](docs/GUIDE.md#capture-tools)

**Keep future originals** starts off. When enabled, it saves unedited PNGs. GIFs are always saved. Clearing Recent leaves these files in the captures folder until you delete them.

### 1.0.0 release candidate

[Release checklist](specs/023-stable-release/spec.md) · The current downloads above still point to Preview 7.

Use **Tab** and **Shift + Tab** to reach the edit tools. Press **Enter** to choose a tool. Use the arrow keys to position the cursor and **Enter** to mark each endpoint. In the video editor, focus **Seek**, **From** or **To**. Use **Left** and **Right** to adjust by 0.1 seconds or hold **Shift** for one second. Press **Enter** to refresh the preview at the seek position.

[Recording guide](docs/RECORDING.md) · [Help and troubleshooting](docs/SUPPORT.md) · [Verification by platform](specs/020-production-readiness/results.md) · [Release checks](specs/022-release-verification/results.md) · [FFmpeg packages](docs/FFMPEG.md)

Press **F1** on the main card to reopen the guide, review temporary files or save a diagnostic report. With a local FFmpeg installation, record and drag MP4 or WebM clips. MP4 uses software encoding by default and can test hardware encoders before recording. On Linux, X11 can show verified shortcuts for a selected window. Wayland can crop a monitor shared through the desktop portal. The published Preview 7 ZIPs and the previous Store submission do not include the video recorder.

### Local MCP integration

Use **Settings → AI integration (MCP)** to connect an AI client. Review a fresh capture or a recent group before sharing it once. The feature is off by default. [Connect a local client](docs/MCP.md)

## What stays on your PC

- The last five groups are available for up to ten minutes after the last shot in each group. Closing the card leaves the app running. Quitting clears the list.
- Masking creates a new PNG. The original remains available until removed or expired. Review the result before sharing. Some sites upload immediately on drop.
- Temporary PNGs are unencrypted. Dropped files can remain for at least 15 minutes for delayed reads. Copies in other apps, saved files and clipboard history are independent. [Privacy policy](docs/PRIVACY.md#english)

## Preview status

The [Linux x64 preview](docs/GUIDE.md#linux-x64) is experimental. On X11, choose a region, a window or one monitor on the card. Wayland needs a compatible desktop portal. Selecting the entire desktop can include all monitors. macOS builds are available for development only.

The portable Windows 11 x64 preview checks GitHub daily by default. You can turn off **Check daily** or **Check for updates** manually in Settings. When the tray menu shows **Update available**, open Settings, choose **Download update**, save your captures, then choose **Install and restart**. Preferences carry over. Restarting clears recent captures.

Preview 3 and earlier require one manual upgrade. Save your images, quit from the tray and extract the new ZIP into a writable folder. Keep the name **SnapperDrop.exe**. The app verifies a signed update feed and the downloaded files. The executable has no Authenticode signature, so Windows may warn on first launch. [Update details and recovery](docs/UPDATES.md)

[Build and test](docs/DEVELOPMENT.md) · [Release checks and open work](docs/ROADMAP.md) · [Report a problem](https://github.com/yono92/snapperdrop/issues)
