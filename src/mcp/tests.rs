use super::*;
use iced::futures::{channel::mpsc, StreamExt};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

// The endpoint is scoped to this test binary's PID. No real desktop instance,
// clipboard, screen or AI service participates.
#[tokio::test]
async fn local_mcp_handshake_and_consecutive_photo_and_video_requests() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use rmcp::ServiceExt;
    use serde_json::json;
    use tokio::io::{AsyncBufReadExt, BufReader};
    let (server_io, client) = tokio::io::duplex(65536);
    let mut client = BufReader::new(client);
    let (mut tx, mut rx) = mpsc::channel(1);
    let mut listener = endpoint::Listener::bind().unwrap();
    let server = tokio::spawn(async move {
        let running = server::Server::default().serve(server_io).await.unwrap();
        running.waiting().await.unwrap();
    });
    let desktop = async {
        for _ in 0..4 {
            let stream = listener.accept().await.unwrap();
            bridge::serve(stream, &mut tx).await.unwrap();
            listener.reset();
        }
    };
    let test_image = image::RgbaImage::from_fn(31, 17, |x, y| image::Rgba([x as u8, y as u8, 70, 255]));
    let mut png = Vec::new();
    test_image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let ui = async {
        let req = rx.next().await.unwrap().unwrap();
        assert_eq!(req.tool, Tool::Window);
        assert!(req.respond(Err(Failure::Cancelled)));
        let req = rx.next().await.unwrap().unwrap();
        assert_eq!(req.tool, Tool::Latest);
        assert!(req.respond(Ok(vec![png.clone()])));
        let req = rx.next().await.unwrap().unwrap();
        assert_eq!(req.tool, Tool::Video);
        assert!(req.respond(Ok(vec![
            [b"SDVF".as_slice(), &1234u32.to_be_bytes(), &png].concat()
        ])));
        let req = rx.next().await.unwrap().unwrap();
        assert_eq!(req.tool, Tool::Video);
        assert!(req.respond(Ok(vec![b"\x00\x00\x00\x0cftypisom".to_vec()])));
        assert!(!req.respond(Err(Failure::Cancelled)));
    };
    let calls = async {
        for (id, method, params) in [
            (
                1,
                "initialize",
                json!({"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}),
            ),
            (2, "tools/list", json!({})),
            (
                3,
                "tools/call",
                json!({"name":"capture_window","arguments":{"path":"not allowed"}}),
            ),
            (4, "tools/call", json!({"name":"capture_window","arguments":{}})),
            (
                5,
                "tools/call",
                json!({"name":"get_latest_capture","arguments":{}}),
            ),
            (
                6,
                "tools/call",
                json!({"name":"request_video_review","arguments":{}}),
            ),
            (
                7,
                "tools/call",
                json!({"name":"request_video_review","arguments":{}}),
            ),
        ] {
            let msg = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
            client.write_all(format!("{msg}\n").as_bytes()).await.unwrap();
            let mut line = String::new();
            client.read_line(&mut line).await.unwrap();
            let response: serde_json::Value = serde_json::from_str(&line).unwrap();
            assert_eq!(response["id"], id);
            let result = &response["result"];
            match id {
                1 => {
                    assert_eq!(result["serverInfo"]["name"], "snapperdrop");
                    client
                        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
                        .await
                        .unwrap();
                }
                2 => assert_eq!(result["tools"].as_array().unwrap().len(), 6),
                3 => assert!(response["error"].is_object()),
                4 => assert_eq!(result["isError"], true),
                5 => {
                    let image = &result["content"][0];
                    assert_eq!(image["mimeType"], "image/png");
                    let bytes = STANDARD.decode(image["data"].as_str().unwrap()).unwrap();
                    assert_eq!(bytes, png);
                    assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8(), test_image);
                }
                6 => {
                    assert_eq!(result["content"][0]["text"], "Frame at 1234 ms");
                    assert_eq!(result["content"][1]["mimeType"], "image/png");
                }
                7 => {
                    let resource = &result["content"][0]["resource"];
                    assert_eq!(resource["mimeType"], "video/mp4");
                    assert!(resource["uri"].as_str().unwrap().starts_with("snapperdrop://"));
                    assert_eq!(
                        STANDARD.decode(resource["blob"].as_str().unwrap()).unwrap(),
                        b"\x00\x00\x00\x0cftypisom"
                    );
                }
                _ => unreachable!(),
            }
        }
    };
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        tokio::join!(desktop, ui, calls);
    })
    .await
    .unwrap();
    drop(client);
    server.await.unwrap();
}

#[tokio::test]
async fn bridge_shares_approved_group_in_order_once() {
    let (mut desktop, client) = tokio::io::duplex(128);
    let (mut tx, mut rx) = mpsc::channel(1);
    let images = vec![b"\x89PNG\r\n\x1a\none".to_vec(), b"\x89PNG\r\n\x1a\ntwo".to_vec()];
    let (served, result, ()) = tokio::join!(
        bridge::serve(&mut desktop, &mut tx),
        bridge::exchange(client, Tool::Group),
        async {
            let request = rx.next().await.unwrap().unwrap();
            assert_eq!(request.tool, Tool::Group);
            assert!(request.respond(Ok(images.clone())));
            assert!(!request.respond(Ok(images.clone())));
        }
    );
    served.unwrap();
    assert_eq!(result.unwrap().unwrap(), images);
}

#[tokio::test]
async fn bridge_disconnect_revokes_the_pending_request() {
    let (desktop, mut client) = tokio::io::duplex(128);
    let (mut tx, mut rx) = mpsc::channel(1);
    let (served, request) = tokio::join!(bridge::serve(desktop, &mut tx), async {
        client.write_u8(Tool::Region as u8).await.unwrap();
        let req = rx.next().await.unwrap().unwrap();
        drop(client);
        req
    });
    served.unwrap();
    assert!(!request.live(std::time::Instant::now()));
    assert!(!request.respond(Ok(vec![vec![1]])));
}

#[tokio::test]
async fn bridge_rejects_unexpected_counts_and_oversize_before_allocating() {
    for (count, size) in [(0, 0), (2, 8), (1, (LIMIT_BYTES + 1) as u32)] {
        let (mut desktop, client) = tokio::io::duplex(128);
        let ((), result) = tokio::join!(
            async {
                let _ = desktop.read_u8().await.unwrap();
                desktop.write_u8(count).await.unwrap();
                desktop.write_u32(size).await.unwrap();
            },
            bridge::exchange(client, Tool::Region)
        );
        assert!(result.is_err());
    }
}
