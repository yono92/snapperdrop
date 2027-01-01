# 019 · Screen recording and MP4 drag and drop

[한국어](spec.md) · [Implementation plan](plan.md) · [Tasks and acceptance tests](tasks.md) · [Product principles](../../docs/PRINCIPLES.md)

**Draft · 2027-01-01 · [Development status and open checks](results.md)**

The priorities follow the requested scope. The storage location, defaults, numerical targets and MCP payload format are proposals to validate. No release version has been assigned.

## User story

A developer wants to show a browser bug. They select a window, start recording, pause while entering private information and resume. When they stop, a card appears with the saved video. They drag it onto a bug report, inspect the attachment and decide when to submit it. Their existing photo group stays intact.

| Phase | User capabilities | Acceptance |
| --- | --- | --- |
| P0 | Record a region, window or one display. Start, pause, resume, stop, customize shortcuts and drag a saved MP4. | FR-01–05 · AT-01–06 and AT-12 on each target |
| P1 | Choose audio, frame rate and quality. Play, trim and export as GIF. | FR-06–09 · P0 regression tests and AT-07–09 |
| P2 | Show clicks and shortcuts. Approve a clip for analysis by an MCP client. | FR-10–11 · Earlier regression tests and AT-10–11 |

### Recording flow

1. Choose **Record screen** on the card, tray or menu bar, or use the assigned shortcut. The picker opens in **Region** mode. **Add capture** and the [existing five-second GIF action](../018-capture-tools/spec.md) remain separate.
2. Check the source, save location and audio state. Select **Start recording**. Permission prompts, selection and setup stay out of the recording. Esc cancels before recording begins.
3. Show **Recording** or **Paused**, elapsed active time, audio status, **Pause / Resume** and **Stop**. Keep controls available when the card collapses. A single Esc during recording cannot discard work.
4. **Stop** closes the inputs and shows **Saving**. On success, show **Saved**, a poster image, duration, file size and **Open folder**. The card is immediately draggable without a save dialog or another conversion. Playback and editing arrive in P1.

## P0 · Record and deliver

### FR-01 · Source boundaries

| Mode | Included content | Changes during recording |
| --- | --- | --- |
| Region | Physical pixels in a fixed rectangle on one monitor, including windows that move over it. | Stop if coordinates or scaling become invalid. Never extend past the selection. |
| Window | The selected window follows its own movement. A covering window must never appear in its frames. | Stop if minimization, closure, resizing or other changes invalidate the source or dimensions. Never switch to a window with the same title. |
| Full screen | One display confirmed by the user. | Stop if removal, rotation or a resolution change invalidates the target. |

Keep the picker and SnapperDrop cards out of the recording. Place the controls outside the source or exclude them from capture. If the user cannot stop safely while keeping controls out of frame, disable that mode. Denied permissions, unsupported sources and protected content must never trigger a switch to another source or a wider capture.

### FR-02 · Session controls

- Allow one session. From selection through saving, reject new screenshots, GIFs, scrolling captures and MCP requests as busy. Never queue them. Block recording during edits, file drags and shortcut assignment.
- Pause all video and audio intake. Revalidate permissions and the original source on resume. Exclude paused intervals from the timer and every track. Allow stopping while paused.
- Process stop once. Quit and update restarts offer **Stop and save** or a return to the current recording state. Defer exit until saving finishes. Cancelling exit while paused keeps the session paused.
- On screen lock, sleep, permission loss or source loss, cut off input and require a new user action to record again. Mark any verified playable portion as interrupted. Keep incomplete or corrupt output off the card and out of drags.

### FR-03 · MP4 storage

Start with **H.264 in MP4, targeting 30 FPS with audio off**. Recording continues beyond five seconds. Use black padding for odd dimensions without reading adjacent pixels. Report unsupported dimensions before recording.

Explain before starting that recordings persist in `Captures` beside the settings file, independently of automatic PNG archiving. Closing the card, clearing history and quitting preserve saved files. Check the destination, write access, space and encoder before starting. Monitor disk space while recording. Use unique names, preserve existing files and show recovery steps on storage or encoder failure.

### FR-04 · Video card and file transfer

**Recent video** reopens the last successful video card in this session. Earlier videos remain in the save folder. Preserve photo history, five-photo groups, the shell handle, image copy and photo MCP tools. Drag exactly one complete MP4 matching the visible version as a copy. Allow a retry after cancellation or rejection. A successful drop does not prove an upload completed. If the file has changed or moved, block the transfer and offer **Open folder**.

### FR-05 · Shortcuts and platforms

Add two independent entries under **Settings → Shortcuts**. Both start unassigned. **Open recording picker / Stop** opens the picker when idle and stops an active or paused session. **Pause / Resume** only affects an active or paused session. Ignore repeats and duplicate events. Preserve previous bindings on conflicts or save failures, and allow reassignment and removal. Leave system and existing capture, copy and recent shortcuts intact.

Target Windows 11 x64, Apple Silicon and Intel Macs, and Linux x64 on X11, GNOME Wayland and KDE Plasma Wayland. Direct users to system settings where the desktop owns global bindings. Provide in-app controls without requiring a tray or global shortcuts. Explain unavailable modes. Only claim combinations that pass the [native checks](tasks.md).

## P1 · Audio, quality and editing

| ID | Requirement | Expected result |
| --- | --- | --- |
| FR-06 | Independent system audio and microphone switches, both off by default. Allow device selection. | Support silence, system only, microphone only and both. Warn that system audio may include other apps. Omit the audio track for silence. Mix selected inputs in sync. Never substitute a device after denial or disconnection. |
| FR-07 | Select 15, 30 or 60 FPS and smaller file, standard or high quality before starting. | Default to 30 FPS and standard quality. Persist settings. Explain unsupported combinations in advance and report dropped frames afterward. |
| FR-08 | Play, pause, seek, mark a range and **Save as new MP4**. | Include the start and exclude the end. Trim all tracks together without leaking adjacent frames or audio. Show the new version and allow returning to the original. |
| FR-09 | **Export GIF** for the entire recording or a range. | Show duration, dimensions and loss of sound. Propose a 30-second limit and proportional sizing within 1280 × 720. Have the user shorten or resize oversized selections. Preserve the original and allow dragging the resulting GIF. |

## P2 · Input effects and AI analysis

### FR-10 · Clicks and shortcuts

Offer two independent switches, off for each new session. Show clicks within the chosen source only. Limit key display to approved navigation and editing shortcuts. Never collect or persist typed text, IME composition, passwords, clipboard contents or raw key history. Suppress key display whenever focus or sensitive-input status is uncertain. Unsubscribe on pause and stop. Explain before starting that the effects become part of the saved pixels.

### FR-11 · User-approved video review through MCP

1. Require a separate **Allow video sharing** switch in addition to [local MCP](../017-mcp-server/spec.md). Default it to off. A client request alone cannot start recording, open a file or retrieve the latest video.
2. The user chooses a completed recording and a time range, then reviews the exact clip or timestamped frames. Strip audio unless the user explicitly includes it for this clip.
3. Show the format, size, audio state and the possibility that the AI client will forward data externally. **Send once** releases only the reviewed result for that request. The receiving client performs the analysis.
4. Invalidate approval on cancellation, timeout, disconnect, file or range change, or revoked access. If a clip is too large or unsupported, require a fresh selection and approval for a shorter clip or frames. Exclude automatic uploads, file path sharing, unattended recording and live streaming.

## Release criteria

Verify Korean and English, keyboard operation, and status text alongside icons in every phase. Preserve existing work on permission denial. Keep pixels, window titles, local paths, keystrokes and audio out of logs. Publish support claims only for phases and environments with [recorded evidence](tasks.md).
