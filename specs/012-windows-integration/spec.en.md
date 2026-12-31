# 012 · Capture with Print Screen on Windows

[한국어](spec.md) · [Implementation plan](plan.md) · [State model](data-model.md) · [Input and launch contract](contracts/windows.md) · [Tasks and tests](tasks.md)

**Preview 5** · December 31, 2026 · Windows 11 x64 · [Test scope](results.md)

After signing in to Windows, a user working in another app can press Print Screen to open SnapperDrop’s area picker. They can keep their existing capture shortcut and turn this behavior off at any time.

The portable ZIP introduces these options first. The submitted Store package `1.0.3.0` is unchanged. The MSIX sign-in task is limited to local test packages pending login activation tests.

## Scope

| Priority | What the user can do |
| --- | --- |
| P1 | Use Print Screen as an extra capture key while SnapperDrop is running. Resolve conflicts, retry or turn it off. |
| P1 | Start SnapperDrop at Windows sign-in and choose whether to display the card or start quietly in the tray. |
| P2 · Research | Investigate whether Windows can route Win + Shift + S to an app the user selects. Withhold the default-app control and any support claim until verified. |

P1 leaves Snipping Tool installed and does not intercept Win + Shift + S, Alt + Print Screen or Win + Print Screen. macOS and Linux shortcut settings stay unchanged.

## Settings

Open **Settings → Windows integration** from the full card, folded card or tray. Use a separate view so help and navigation remain accessible on small displays.

| Control | Initial behavior |
| --- | --- |
| Use Print Screen to capture | Off. Keep the existing capture shortcut. |
| Start at sign-in | Do not register automatically. Reflect existing Windows registration. |
| Start in the system tray at sign-in | Selected by default. Editable when startup is enabled. |
| Open Windows keyboard settings | Open only when requested. |
| Open Startup apps | Show registration status and explain how to change it in Windows. |

### US1 · Capture from another app

1. Enable **Use Print Screen to capture**. Show the existing shortcut and explain that SnapperDrop must be running.
2. If Snipping Tool opens, go to **Settings → Accessibility → Keyboard** in Windows and turn off the option that opens screen capture with Print Screen. Return to SnapperDrop and select **Retry**. Users may keep their Windows settings and continue using their original shortcut.
3. Press Print Screen while another app has focus. Open the existing [capture picker](../008-capture-modes/spec.md) once with Area selected. Create an image only after the user confirms an area, window or monitor.
4. Cancel to preserve the current group and its order. Confirm to start a new group. Use **+ Add capture** to append to an existing group.

### US2 · Start at sign-in

1. Enable **Start at sign-in**. With tray startup selected, the next sign-in opens no card or picker. Clear that option to open the main card at sign-in.
2. Manual launch and Recent still open the card. A late startup request must leave an existing window and its work untouched.
3. Quit releases the keys for this session and preserves the startup choice. Turning off startup lets the current session continue.

### US3 · Recover or restore previous behavior

If registration fails, offer **Open Windows keyboard settings**, **Retry** and **Turn off**. Keep the original keys and tray available. Avoid guessing which app owns the key. Respect changes made in Windows and indicate when policy prevents a change.

To restore the previous behavior, turn off Print Screen in SnapperDrop and restore the Windows keyboard option if you changed it. Disable startup separately. For the ZIP, prompt users to remove the startup entry before moving or deleting the folder.

## Requirements

| ID | Behavior |
| --- | --- |
| FR-001 | Require explicit opt-in. Installation, first launch, updates and preference recovery never enable either integration on their own. |
| FR-002 | Keep Print Screen independent of capture, recent and copy bindings. Resetting a shortcut leaves this option unchanged. |
| FR-003 | Prevent repeat or delayed captures and lost edits during selection, editing, dragging and shortcut recording. Never monitor the clipboard, copy automatically or fall back to a full-screen capture. |
| FR-004 | Distinguish the saved preference from live registration. Explain the current session and next launch after a registration, release or save failure. |
| FR-005 | Manage only the current user’s entry for this distribution. Respect Windows startup controls and policy. |
| FR-006 | Keep tray startup in the background. If both the tray and Recent shortcut are unavailable, open Settings to allow recovery. |
| FR-007 | Provide English and Korean help, visible focus, keyboard navigation and status cues that work without color. |
| FR-008 | Preserve unrelated hotkeys and startup entries across exit, removal, relocation and failed updates. Let users change Windows settings themselves. |

## Acceptance criteria

Evaluate MSIX and ZIP separately on Windows 11. These are targets for future tests.

| ID | Expected result |
| --- | --- |
| SC-001 | Fresh installs and upgrades preserve existing preferences and add no active shortcut or enabled startup entry. |
| SC-002 | Five presses in Explorer and five in a browser each open a single picker. The existing shortcut still works. All three Windows combinations retain their previous behavior. |
| SC-003 | Holding the key, pressing again during selection, editing, dragging, recording a shortcut and cancelling with Esc produce zero unintended images, clipboard writes or queued actions. |
| SC-004 | Test an occupied key and Windows opening Snipping Tool separately. Recover, retry, disable and restore the original behavior in both cases. |
| SC-005 | Sign in three times per startup mode. Observe one resident process and one tray icon per session. Disable startup and confirm no launch on the next sign-in. |
| SC-006 | Follow the [test matrix](tasks.md) for external disablement, delayed tray registration, simultaneous loss of access, duplicate launches, save failures, updates and removal. No unrelated entry changes. |
| SC-007 | All actions and recovery text remain accessible by keyboard in both languages, both themes and at 100% and 150% display scaling. |
