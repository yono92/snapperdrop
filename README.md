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
  <a href="https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.2/SnapperDrop-Windows-x64.zip"><img src="assets/download-en.svg" width="332" alt="Download Preview 2 for Windows 11 x64 (ZIP)"></a>
</p>

<p align="center">
  <a href="https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.2">Preview 2 · SHA-256</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/releases">All releases</a> &nbsp;·&nbsp;
  <a href="docs/GUIDE.md">User guide</a> &nbsp;·&nbsp;
  <a href="https://github.com/yono92/snapperdrop/issues/new/choose">Report a bug</a>
</p>

<p align="center">
  <img src="assets/card-en.png" width="348" alt="A single capture with Copy, Edit and Add capture controls">
  &nbsp;
  <img src="assets/group-en.png" width="348" alt="Three screenshots with a Drag all 3 handle">
</p>

## Take your first screenshot

1. Extract the ZIP and run **SnapperDrop.exe**. No installation is required.
2. Press <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>F9</kbd> and drag a rectangle. To pick a window, press <kbd>2</kbd>. For an entire monitor, press <kbd>3</kbd>.
3. Drag the image from the card into a folder or file drop area. For several images, choose **＋ Add capture** and drag the **Drag all** handle.

> The screenshots show the development build. In the Preview 2 download, **＋ Add capture** is labeled **＋ Add shot**.

## Controls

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

Open **… → Settings** on the card or **Settings** from the tray. **System** uses Korean on Korean-language Windows and English otherwise. Choose **한국어** or **English** to switch immediately.

Click a shortcut and press the new combination. Press Esc to cancel or **Reset** to restore a default. Try Ctrl + Shift with A–Z, 0–9 or F1–F11. A **!** means Windows could not register that shortcut. If reassignment fails, the previous working key stays active. [Full key rules and troubleshooting](docs/GUIDE.md)

<details>
<summary>Show language and shortcut settings</summary>
<p align="center"><img src="assets/settings-en.png" width="360" alt="Settings in English"></p>
</details>

## What stays on your PC

- The last five groups are available for up to ten minutes after the last shot in each group. Closing the card leaves the app running. Quitting clears the list.
- Masking creates a new PNG. The original remains available until removed or expired. Review the result before sharing. Some sites upload immediately on drop.
- Temporary PNGs are unencrypted. Dropped files can remain for at least 15 minutes for delayed reads. Copies in other apps, saved files and clipboard history are independent. [Storage and privacy](docs/GUIDE.md#storage-and-privacy)

## Preview status

This portable build is unsigned, so Windows may display a warning. It has no automatic updater. Save anything you need, quit from the tray and extract the next version to a new folder. Windows 11 x64 is the only runtime in this preview. macOS and Linux do not have runnable releases yet.

[Build and test](docs/DEVELOPMENT.md) · [Release checks and open work](docs/ROADMAP.md) · [Report a problem](https://github.com/yono92/snapperdrop/issues)
