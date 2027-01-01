# 017 · Implementation and checks

[Specification](spec.md) · [Plan](plan.md) · [Verification record](results.md)

- [x] T001 · SC-001 · Add an isolated stdio entry point, official Rust SDK, empty tool schemas, and an executable handshake test.
- [x] T002 · SC-002 · Persist opt-in preferences, restrict recent and group requests and clear dependent permissions when disabling.
- [x] T003 · SC-003 · Route capture modes to the native picker and intercept the selection before normal history or archive storage.
- [x] T004 · SC-004 · Resolve only visible photos in the newest live group. Reject stale source revisions before responding.
- [x] T005 · SC-005 · Bound the response, require a matching review, handle cancellation and test consecutive local requests.
- [x] T006 · SC-006 · Add Korean and English settings, client snippets and privacy guidance. Render panels with synthetic data.
- [ ] T007 · SC-003~006 · Run the following live exercise on each operating system and client before declaring support. Keep Store launch results separate.

## Live exercise

Use test images and an isolated AI account with no sensitive data. Record the OS, build, distribution, client version and whether the client passed the image to a remote provider.

1. Verify discovery with integration off. Call a capture tool and confirm the desktop does not take a screenshot.
2. Enable MCP. Request a region, window and display separately. Cancel once in the picker and once at review. Share a test pattern once. Check dimensions and content in the receiver. Confirm the MCP capture did not enter Recent or the automatic archive.
3. With history permissions off, request the newest group. Enable recent access alone and confirm a group request still fails. Enable group access and verify a mixed group of five in order. Confirm edited images reveal no hidden source.
4. Close the AI client during selection and again during review. Press Esc if the picker remains. A later request must start over and show no previous review.
5. Verify the four copied client entries with a non-ASCII executable path. Disable integration, quit both processes and remove the entries. Confirm no shared image, path or approval was logged.
