# 017 · Local MCP server

[Setup in English and Korean](../../docs/MCP.md) · [Plan](plan.md) · [Tasks](tasks.md)

A user asks an AI app to inspect a screenshot. SnapperDrop lets them choose the target, review the exact image or group, then approve that single response. A rejected or stale request must never return pixels.

| Criterion | Observable result |
| --- | --- |
| SC-001 | The same executable supports a headless `--mcp` mode. A local client can initialize, discover five tools and exit without starting the desktop or checking for updates. |
| SC-002 | All permissions default to off. Recent and group access require separate choices. Disabling the integration resets both. No client configuration changes automatically. |
| SC-003 | The three capture tools require a local start action and a separate share action. A fresh request never enters SnapperDrop history, automatic archives or clipboard. |
| SC-004 | Recent calls use the newest unexpired group, preserve order and show the visible edited version. A change to the source revision invalidates the request. |
| SC-005 | Cancellation, stale events, client disconnect, oversized output and unexpected arguments return no images. The app never accepts caller-supplied paths, coordinates, or URLs. |
| SC-006 | The user can copy a client entry in either language and see every image before sharing. Record platform checks and live client trials separately. |

OCR, unattended screen monitoring, remote hosting, automatic client installation and bulk history enumeration are outside this feature.
