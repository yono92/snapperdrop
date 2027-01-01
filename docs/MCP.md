# SnapperDrop MCP

[한국어](#한국어) · [Privacy](PRIVACY.md) · [Development](DEVELOPMENT.md)

## Share a screenshot with an AI app

In Preview 7 for Windows or Linux, open **Settings → AI integration (MCP)**. Earlier previews and the previously submitted Store package do not contain this feature.

1. Open SnapperDrop. Enable **Allow local MCP requests**. Leave recent captures and groups off unless you want to share them.
2. Choose **Codex**, **Claude Desktop**, **Cursor** or **VS Code** to copy a configuration using the running executable’s absolute path. Merge the entry with existing settings. Preserve other servers. Reload the client.
3. Leave the desktop app running. Ask the AI app to “Use SnapperDrop to let me select an error message, then explain it.”
4. Check that you initiated the request. Choose **Start capture**, select the content and check every image. **Share once** sends the previewed PNGs to the requesting local process. Cancel if anything looks unfamiliar. Press Esc in the picker to stop.

| Client | Where the copied entry goes |
| --- | --- |
| Codex | Add the `[mcp_servers.snapperdrop]` table to the user’s `~/.codex/config.toml`. |
| Claude Desktop | Merge `snapperdrop` into `mcpServers` in `claude_desktop_config.json`. |
| Cursor | Merge it into `mcpServers` in the user’s `~/.cursor/mcp.json`. |
| VS Code | Use **MCP: Open User Configuration** and merge the entry into `servers`. |

The client launches a second copy of the executable with the single argument `--mcp`. This [stdio server](https://modelcontextprotocol.io/specification/2026-07-28/basic/transports) uses a local pipe or Unix socket to contact the running desktop app. It has no HTTP listener, hosting account or AI API key. A client that only supports remote URLs cannot use this mode. Tool discovery works without the desktop connection. Actual sharing requires an enabled, running desktop app.

### Tools

Preview 7 has five screenshot tools. The recording development build adds a sixth tool. All tools accept `{}`. The client cannot specify screen coordinates, window IDs, file paths or a destination. The user has the final choice of what to capture.

| Name | Request |
| --- | --- |
| `capture_region` | Start with an area selection. |
| `capture_window` | Start with a window selection. |
| `capture_screen` | Capture one selected monitor on Windows or X11, the main display on macOS or potentially all displays on Wayland. Check the prompt before starting. |
| `get_latest_capture` | Review the last image in the newest unexpired group. Requires recent access. |
| `get_capture_group` | Review the entire newest group in order, up to five images. Requires both recent and group access. |
| `request_video_review` | [Recording development builds](RECORDING.md) only. Requires video opt-in and the visible completed MP4 or WebM card. Review the selected range as an MP4 or up to five frames. |

A fresh MCP capture bypasses SnapperDrop history, automatic archives and clipboard. The OS or a capture portal may create its own file. To mask sensitive information, cancel, capture normally, apply the edit and request the latest image. Confirm the edited result before sharing. The requesting process runs under your account. SnapperDrop cannot verify which AI service receives the result. That service may store or upload it.

### Limits and recovery

- Each request expires after 90 seconds. Clients may time out sooner. If a native picker is still open after disconnect, press Esc. Late results are discarded.
- Images are PNGs with a maximum long edge of 1,920 pixels. The combined PNG limit is 8 MiB before base64. Try a smaller area if the client rejects a large response.
- Finish any active selection, edit, pin or drag before requesting another capture. Check the desktop app’s settings and permissions if a call fails. Never share an unexpected prompt.
- Turn off **Allow local MCP requests** to stop the listener and clear both optional permissions. Remove the server entry from the AI app to stop it launching the helper. Close the helper before replacing or moving the executable. Copy the configuration again if its path changes. Store execution paths and packaged launches need separate verification.

## 한국어

[화면 녹화 개발판](RECORDING.md#한국어)에는 여섯 번째 도구인 `request_video_review`가 있습니다. 녹화를 시작할 수 없으며, 영상 공유를 따로 켜고 MP4 또는 WebM 카드를 열어 구간을 선택해야 합니다. 검토한 MP4나 최대 5장의 프레임만 한 번 전송합니다. 소리는 기본 제외합니다.

Windows와 Linux 미리보기 7의 **설정 → AI 연동 (MCP)** 메뉴에서 사용할 수 있습니다. 이전 미리보기와 기존 Store 제출본에는 들어 있지 않습니다.

1. SnapperDrop을 열고 **이 PC에서 MCP 요청 받기**를 켭니다. 이전 사진을 공유할 때만 최근 캡처를 허용하세요. 묶음을 보내려면 최근 묶음 요청도 허용해야 합니다.
2. AI 앱 이름을 눌러 설정을 복사합니다. 위 표에서 해당 앱의 설정 파일을 찾고 기존 항목을 유지한 채 SnapperDrop 항목만 추가합니다. AI 앱에서 MCP 설정을 다시 불러옵니다.
3. SnapperDrop을 실행해 둔 채 AI 앱에 “SnapperDrop으로 내가 선택한 오류 화면을 보고 원인을 설명해 줘”라고 요청합니다.
4. 본인이 요청한 작업인지 확인하고 **캡처 시작**을 누릅니다. 영역·창·화면을 선택한 다음 미리보기를 확인합니다. **이번만 전송**을 누르면 해당 요청에 한 번만 보냅니다. 요청하지 않은 창이 뜨면 취소하세요.

AI 앱은 같은 실행 파일을 `--mcp` 인자와 함께 별도 프로세스로 실행합니다. 웹 서버 운영, 포트 개방, 별도의 AI API 키가 필요 없습니다. 원격 URL만 지원하는 클라이언트에는 연결할 수 없습니다. 도구 목록은 데스크톱 앱이 꺼져 있어도 표시됩니다.

- 새 캡처는 SnapperDrop의 최근 목록, 자동 보관 폴더, 클립보드에 넣지 않습니다. 운영체제나 포털은 파일을 남길 수 있습니다. macOS의 화면 요청은 주 화면, Wayland에서는 모든 모니터가 포함될 수 있습니다.
- 가리기가 필요하면 취소한 뒤 일반 캡처로 찍고 편집을 적용하세요. 이후 최근 사진을 요청하고 결과가 맞는지 확인하세요. 최근 사진은 가장 최근 묶음의 마지막 장입니다. 묶음 전송은 최대 5장입니다.
- 요청한 로컬 프로세스에 PNG를 전달합니다. AI 앱이 외부로 전송하거나 보관할 수 있으며 SnapperDrop은 최종 수신 서비스를 확인할 수 없습니다.
- 요청은 90초에 만료되며 클라이언트가 먼저 종료할 수 있습니다. 선택기가 남아 있으면 Esc로 닫으세요. 사진은 긴 변 최대 1,920픽셀, PNG 합계 최대 8 MiB입니다.
- 편집·고정·드래그·선택을 마친 뒤 요청하세요. 연동을 끄면 최근 사진과 묶음 권한도 해제됩니다. 실행 파일 교체 전에는 AI 앱의 MCP 연결을 끊고, 경로가 바뀌면 설정을 다시 복사하세요. Store판 실행 경로는 별도 검증이 필요합니다.
