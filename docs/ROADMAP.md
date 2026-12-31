# Platform status and release checks

## Preview 5

Print Screen and sign-in startup are opt-in on the portable Windows build. Keep the Store startup task in test packages until activation and real login tests pass. [Windows integration results](../specs/012-windows-integration/results.md)

## Preview 4

Portable Windows x64 builds check a signed update feed daily. Users can disable checks, check manually and choose when to download and restart. [Updates and recovery](UPDATES.md)

## Preview 3

The Windows 11 x64 preview updates the selection overlay and adds a Settings button to both card sizes. All 87 desktop tests passed, including simulated tray clicks during capture processing and card creation. Direct clicks in the Windows notification area and live mixed-DPI display testing remain open. See the [verification record](VERIFICATION.md).

## Preview 2

| Target | Evidence | Availability |
| --- | --- | --- |
| Windows 11 x64 GNU | 79 desktop tests passed, including Windows hotkey replacement, two synthetic windows and English/Korean renders. 75 default release tests passed separately. | Unsigned portable preview |
| macOS Apple Silicon | Cross-target Rust check of the application and tests. The transitive dependency `block 0.1.6` triggered a future-compatibility warning. | No native capture or distribution |
| Linux x64 | Cross-target Rust check of the application and tests | No native capture or distribution |

The Windows tests include simulated pointer events, real Windows hotkey registrations and a graphics capture of overlapping synthetic windows. They do not establish that another program accepts a drop. [Build record and checksums](VERIFICATION.md)

## Before a stable Windows release

- [ ] Exercise area, window and single-monitor capture with mixed DPI, negative monitor origins, permission denial, display changes and cancellation. Check that the card and picker never appear in the result.
- [ ] Test individual and grouped drops of 1, 3 and 5 images in Explorer and a browser file input. Verify decoded pixels, order, cancellation, retry and a delayed read near the 15-minute limit. Use synthetic images.
- [ ] Test both languages after restarting, actual tray clicks, custom global shortcuts, a preoccupied shortcut and copying the last image with the card focused. Verify that another app's Copy still works.
- [ ] Test masks, undo, restoration, clearing history, expiration and cleanup after a forced exit. Record idle and peak memory with five high-resolution images.
- [ ] Validate Authenticode signing, install, uninstall and recovery on a clean Windows machine. Verify an in-app upgrade across two public releases.

## Porting plan

The storage policy, editor, translations and [preference model](../src/preferences.rs) are shared. Settings store a primary modifier independent of Windows virtual key codes. On macOS it maps to Command. The [Windows adapter](../src/platform/native/desktop.rs) owns hotkey registration. The Windows drag dependency is target-specific.

Check shared code from a host with the Rust targets installed.

```sh
cargo check --locked --tests --target aarch64-apple-darwin
cargo check --locked --tests --target x86_64-unknown-linux-gnu
```

These checks do not link or run the app on either target. Normal launch outside Windows remains disabled. Unused platform code currently generates warnings.

1. On macOS, implement screen recording permission and capture, global keys, menu bar, clipboard, file drag and scaling. Test denial and recovery, Finder and browser drops, then signing and notarization.
2. On Linux, separate Wayland and X11 behavior. Verify portal support, user-selected shortcuts, clipboard lifetime, file manager and browser drops on GNOME and KDE. Make unavailable actions explicit.
3. On each target, test native startup, localized fonts and icons, storage paths, shortcuts and a complete capture-to-drop cycle before offering downloads.
