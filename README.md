# SnapperDrop

**English** · [한국어](README.ko.md)

<img src="assets/snapper.svg" width="96" height="96" alt="Snapper, the turtle mascot" align="right">

Capture a region, a window or one entire monitor. Drag the image straight into a folder or a website’s attachment area as a PNG. Collect up to five shots and drop them together.

**[Download for Windows 11 x64 (ZIP)](https://github.com/yono92/snapperdrop/releases/download/v0.1.0-preview.2/SnapperDrop-Windows-x64.zip)**

[Preview 2 release notes and SHA-256](https://github.com/yono92/snapperdrop/releases/tag/v0.1.0-preview.2) · [All releases](https://github.com/yono92/snapperdrop/releases)

## Take your first shot

1. Extract the ZIP and run **SnapperDrop.exe**. No installer is required.
2. Press **Ctrl + Shift + F9** and drag a rectangle. Press **2** to pick a window or **3** for a monitor instead.
3. Drag the preview to a folder or a file drop area. Check the destination before closing the card.

<p align="center">
  <img src="assets/card-en.png" alt="Capture card with Copy, Edit and Add shot" width="360">
  &nbsp;
  <img src="assets/settings-en.png" alt="Language and shortcut settings" width="360">
</p>

## Controls

| Action | Default control |
| --- | --- |
| Start a capture | Ctrl + Shift + F9, even while another app is active |
| Choose a mode | 1 for area, 2 for window, 3 for screen, Esc to cancel |
| Open the latest capture | Ctrl + Shift + F10 anywhere |
| Copy the last image on the active card | Ctrl + C while the main card has focus |
| Copy a specific image | Click **Copy** below it |
| Collect and share several images | **Add shot**, then drag **Drag all** |
| Mask details, draw arrows or join images | **Edit** or **Edit & join**, then apply |
| Browse or clear recent captures | Clock icon or R on the card, then **Clear all** to remove every entry |
| Quit | Click the system tray icon and choose **Quit** |

### Language and shortcuts

Open **… → Settings** on the card or **Settings** from the tray. **System** uses Korean on Korean-language Windows and English otherwise. Choose **한국어** or **English** to switch immediately.

Click a shortcut and press the new combination. Press Esc to cancel or **Reset** to restore a default. Try Ctrl + Shift with A–Z, 0–9 or F1–F11. A **!** means Windows could not register that shortcut. If reassignment fails, the previous working key stays active. [Full key rules and troubleshooting](docs/GUIDE.md)

## What stays on your PC

- The last five groups are available for up to ten minutes after the last shot in each group. Closing the card leaves the app running. Quitting clears the list.
- Masking creates a new PNG. The original remains available until removed or expired. Review the result before sharing. Some sites upload immediately on drop.
- Temporary PNGs are unencrypted. Dropped files can remain for at least 15 minutes for delayed reads. Copies in other apps, saved files and clipboard history are independent. [Storage and privacy](docs/GUIDE.md#storage-and-privacy)

## Preview status

This portable build is unsigned, so Windows may display a warning. It has no automatic updater. Save anything you need, quit from the tray and extract the next version to a new folder. Windows 11 x64 is the only runtime in this preview. macOS and Linux do not have runnable releases yet.

[Build and test](docs/DEVELOPMENT.md) · [Release checks and open work](docs/ROADMAP.md) · [Report a problem](https://github.com/yono92/snapperdrop/issues)
