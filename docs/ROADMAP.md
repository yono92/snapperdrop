# Platform status and release checks

## Production readiness in development

[020 · English scope](../specs/020-production-readiness/spec.en.md) · [한국어](../specs/020-production-readiness/spec.md) · [Implementation plan](../specs/020-production-readiness/plan.md) · [Acceptance checklist](../specs/020-production-readiness/tasks.md)

The [Preview 9 test results](../specs/020-production-readiness/results.md) track onboarding, diagnostics, storage cleanup, release notes, issue templates, regression testing and accessibility. The same build includes hardware encoding, WebM, Linux AppImage and DEB packages, and macOS system audio. Candidate tests and interactive acceptance are tracked separately. Public release remains on hold.

## Screen recording in development

[019 · Screen recording and MP4 drag and drop](../specs/019-screen-recording/spec.en.md) · [한국어](../specs/019-screen-recording/spec.md) · [Acceptance tests](../specs/019-screen-recording/tasks.md)

[Recording guide](RECORDING.md) · [Implementation and outstanding checks](../specs/019-screen-recording/results.md). Development builds include MP4 recording, trimming, GIF export and optional video review through MCP. Availability varies by desktop. No platform has passed every recording release check.

## Preview 6

Windows 11 x64 and Linux x64 (experimental) have separate signed update feeds. The Windows tray handles a pending Recent action during menu creation. On Linux, the card offers region, window and full screen capture. X11 file drags support GTK targets that ask to inspect a file list before accepting a copy. [Verification and outstanding checks](VERIFICATION.md)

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
- [x] Run the [published update and damaged ZIP checks](https://github.com/yono92/snapperdrop/actions/runs/53092852341) on isolated Windows runners, including first-card acknowledgement and cleanup.
- [ ] Validate Authenticode signing, install, uninstall and recovery on a clean Windows machine. Exercise the full Settings flow from checking for a release to restarting.

## Native desktop development

[013](../specs/013-platform-separation/results.md) shares the card, editor, storage, local launch commands and PNG delivery rules across platforms. Windows retains Print Screen, sign-in startup and the existing update channel.

| Target | Development status | Remaining desktop checks |
| --- | --- | --- |
| [014 · macOS](../specs/014-macos-native/results.md) | Area and window pickers, main display capture, menu bar, keys, clipboard and file drag. The hosted Apple Silicon and Intel jobs run a synthetic card. | Test permissions, Retina displays, Finder and browser drops. Sign with Developer ID and notarize. |
| [015 · Linux](../specs/015-linux-native/results.md) | GNOME and KDE captured a region under Xvfb. X11 tests also cover window and monitor capture. Wayland tests use Weston and mock portals. | Test GNOME and KDE Wayland portal pickers, status menus, shortcuts and drops on physical desktops. |

See [development instructions](DEVELOPMENT.md). [016](../specs/016-desktop-release/results.md) adds packaging, signed platform feeds and rollback. macOS candidates stay in CI until signing, notarization and desktop acceptance checks pass.
