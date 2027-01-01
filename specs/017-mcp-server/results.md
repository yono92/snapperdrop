# 017 · Verification record

2027-01-01 · [Requirements](spec.md) · [Remaining live checks](tasks.md)

| Environment | Observed evidence |
| --- | --- |
| Windows 11 x64 GNU | The development executable accepted a piped MCP initialization with protocol `2025-06-18`, advertised all five tools, rejected a path argument with JSON-RPC error `-32602` and exited on EOF. The stripped local candidate passed the same check. |
| Windows IPC | The Rust SDK test negotiates with a synthetic client and uses a process-specific named pipe. A cancelled window request returns no image. A separate approved request returns PNG image content. |
| Desktop UI | State tests exercise disabled permissions, stale requests, selection, cancellation, disconnect, expiry and group access. The renderer draws the English and Korean settings, request and review panels from synthetic inputs. |
| Linux x64, macOS Apple Silicon and Intel | Cross-target `cargo check --locked --tests` passed on the Windows build host. Rust reports a future compatibility warning for `block 0.1.6`. No native execution was measured. |

Repeat the Windows checks with the project toolchain.

```powershell
cargo test --locked --test mcp_stdio
cargo test --locked --lib --features card-preview mcp -- --include-ignored --test-threads=1
```

The tests use local synthetic data. They do not authorize a real AI client or demonstrate native capture on a user's desktop. Live client interoperability, end-to-end native picker trials and Store execution remain open. This change does not publish a release.
