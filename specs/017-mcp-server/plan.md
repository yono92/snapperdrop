# 017 · Desktop and MCP process boundaries

[Requirements](spec.md) · [Principles](../../docs/PRINCIPLES.md)

- The [stdio adapter](../../src/mcp/server.rs) uses the Rust SDK. It accepts five fixed tools and no data arguments. Logs and paths do not enter the MCP response.
- The [bridge](../../src/mcp/bridge.rs) uses a per-logon Windows pipe or a socket inside the Unix user's private runtime directory. It accepts one operation byte, then a bounded PNG response or a fixed failure code. A disconnected client invalidates its one-shot response. Processes in the same login session are not authenticated as specific AI vendors.
- The [desktop](../../src/iced_ui/ai.rs) owns consent. Keep the ordinary capture operation locked until the picker completes. Abort the temporary reservation and encode in memory. Existing groups use visible photo IDs and revisions. Preserve the original files and expiry rules. Render the same PNGs that the user is about to send.
- Keep separate evidence for native execution, SDK interoperability, synthetic UI tests and cross-target compilation. To roll back, disable sharing, remove the client's entry, stop the helper and use the previous build.
