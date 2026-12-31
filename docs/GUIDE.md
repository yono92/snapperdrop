# SnapperDrop user guide

[English README](../README.md) · [한국어 사용법](../README.ko.md) · [한국어 개인정보 안내](PRIVACY.md)

## Choosing a capture

Use the tray’s **New capture** command or your capture shortcut. Press 1 and drag within one display, press 2 and click a window, or press 3 and click the monitor to capture. **Tab** toggles the toolbar. **Esc** cancels. A window capture can include content hidden behind another window. A monitor capture can include notifications.

Choose **+ Add capture** to take another screenshot in the same group. **New capture** starts a separate group. Drag one thumbnail for one PNG or drag the group handle for all images in order. File acceptance depends on the destination. If a site rejects the drop, try a folder first, then select the saved file from the site's file chooser.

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
