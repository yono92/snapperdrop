# 020 · Production readiness

[한국어](spec.md) · [Implementation plan in Korean](plan.md) · [Work items and acceptance tests in Korean](tasks.md) · [Roadmap](../../docs/ROADMAP.md)

[Implementation and verification](results.md) · **In testing · January 1, 2027** · Baseline [Preview 8 test commit 1bb384c](https://github.com/yono92/snapperdrop/commit/1bb384c7329b2380e09cfef4b9c45fcac0167dc1)

## One development cycle

All seven P1 items and four P2 items belong to the same development cycle. Priorities guide sequencing. Build all candidate packages from one final revision and assess them together. The plan sets no public version or release date.

A first-time user checks language and shortcuts, grants the permissions needed to record a window, exports a WebM excerpt and drops it into a browser. If space runs low, the user can remove eligible temporary files. If a problem persists, the user can inspect a local report before filing an issue. After an upgrade, they can view changes and keep existing preferences.

| ID | Priority | Deliverable | Acceptance |
| --- | --- | --- | --- |
| FR-01 | P1 | Skippable first-run guide for capture, shortcuts, storage and permissions | Distinguish first use, upgrades, unreadable settings and sign-in. Preserve explicit capture and MCP requests. Allow reopening the guide. |
| FR-02 | P1 | Local diagnostic preview and JSON export | Use a bounded in-memory history and allowlisted fields. Save the reviewed data only. No automatic upload, raw errors or personal content. |
| FR-03 | P1 | Storage breakdown and safe cleanup | Distinguish saved media, protected temporary data, reclaimable space and free space. Revalidate ownership and retention at deletion time. |
| FR-04 | P1 | Release information before and after an update | Show a link for a verified offer, a local bilingual summary after successful installation and a way to reopen it. Handle skipped versions, offline use and rollback. |
| FR-05 | P1 | GitHub bug and feature request templates | Extend the existing bilingual bug template and add a feature request template. Reports and attachments remain optional and user-controlled. |
| FR-06 | P1 | Automated regression testing by OS | Run checks on pull requests, schedule desktop integration suites and test candidate packages. Record failures, skipped cases and unsupported configurations separately. |
| FR-07 | P1 | Accessibility and high-DPI coverage | Test keyboard navigation, accessible names, roles, focus, status announcements, mixed-scale displays and Korean and English layouts. |
| FR-08 | P2 | Hardware encoding | Offer automatic, software and verified hardware choices. Confirm the actual encoder and preserve recordings on failure. |
| FR-09 | P2 | WebM recording and export | Keep MP4 as the default. Test WebM capture, trimming, playback, drag, MIME and tracks. Preserve the existing GIF and MCP contracts. |
| FR-10 | P2 | Linux x64 AppImage and amd64 DEB | Retain ZIP. Verify launch, desktop integration, replacement, removal, preservation of user files and distinct update paths. |
| FR-11 | P2 | macOS system audio | Test silent, microphone, system and mixed modes on both Mac architectures. Explain audio scope before starting and handle pause, permission loss and device removal. |

## Implementation order

1. Establish a baseline and assess accessibility, encoder availability, macOS audio scope and Linux packaging constraints.
2. Define preferences migration, capability states, error codes, file ownership, installation type and output format. Enable basic OS checks.
3. Build the UI, diagnostics and storage, media and audio, and Linux packaging work in parallel where dependencies allow. Include translations and tests with each change.
4. Run the cross-feature scenarios E1–E5 and AT-01–11 on the final revision. Publish a support matrix only for verified combinations.

## Safety and evidence

- Defer permission requests until an explicit action requires them. Never enable audio, input effects or MCP through onboarding or upgrades. A window recording can include audio from other windows of the same app under [Apple’s filtering model](https://developer.apple.com/videos/play/wwdc2022/10155/). Explain this before recording.
- Do not collect file paths, account or device identifiers, window titles, keys, clipboard data, media, tokens or raw diagnostic output. The user chooses whether to export a report and share it.
- Protect active work, recovery files, saved captures and dropped PNGs within their [retention period](../../docs/PRIVACY.md). Skip files with uncertain ownership.
- Automated audio tests use generated signals and isolated virtual devices. No further live audio recording is authorized for this work. Report real-device coverage separately from simulated results.
- Record build revision, package hash, environment, input type, measured result and outstanding work. A software fallback cannot establish hardware support.

The [recording acceptance criteria](../019-screen-recording/tasks.md) and [distribution checklist](../../docs/RELEASE.md) remain in force. Encoder distribution, licensing, real desktop endurance, signing, notarization, update recovery and Store review are separate release decisions.
