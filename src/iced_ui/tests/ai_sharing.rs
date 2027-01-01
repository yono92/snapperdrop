use super::*;
use crate::{
    iced_ui::ai::{Client, Intent, Preview, Stage},
    mcp::{Failure, Request, Tool},
};
use image::{Rgba, RgbaImage};

fn ask(app: &mut Trial, tool: Tool) -> (u64, tokio::sync::oneshot::Receiver<crate::mcp::Reply>) {
    let (req, rx) = Request::new(tool);
    let id = req.id;
    let _ = app.update(Message::AiRequest(Ok(req)));
    (id, rx)
}

#[test]
fn mcp_settings_opt_in_is_persistent_and_revocable() {
    let (_dir, mut app) = desktop();
    assert_eq!(
        ask(&mut app, Tool::Region).1.try_recv().unwrap(),
        Err(Failure::Denied)
    );
    let _ = app.show(Page::Ai);
    let _ = app.mcp_intent(Intent::Enabled(true));
    assert_eq!(
        ask(&mut app, Tool::Latest).1.try_recv().unwrap(),
        Err(Failure::Denied)
    );
    assert_eq!(ask(&mut app,Tool::Video).1.try_recv().unwrap(),Err(Failure::Denied));
    let _ = app.mcp_intent(Intent::Video(true));
    assert_eq!(ask(&mut app,Tool::Video).1.try_recv().unwrap(),Err(Failure::Unavailable));
    let _ = app.mcp_intent(Intent::Recent(true));
    assert_eq!(
        ask(&mut app, Tool::Group).1.try_recv().unwrap(),
        Err(Failure::Denied)
    );
    let _ = app.mcp_intent(Intent::Groups(true));
    assert!(Tool::Group.allowed(&Preferences::load(app.settings_file.as_deref())));
    let _ = app.mcp_intent(Intent::Enabled(false));
    let saved = Preferences::load(app.settings_file.as_deref());
    assert!(!saved.mcp_enabled && !saved.mcp_recent && !saved.mcp_groups && !saved.mcp_video);
}

#[test]
fn mcp_fresh_capture_is_transient_and_requires_a_matching_review() {
    let (root, mut app) = desktop();
    app.prefs.mcp_enabled = true;
    app.prefs.keep_captures = true;
    let (id, mut rx) = ask(&mut app, Tool::Window);
    assert_eq!(app.page, Page::AiRequest);
    assert_eq!(
        ask(&mut app, Tool::Region).1.try_recv().unwrap(),
        Err(Failure::Busy)
    );
    let _ = app.mcp_intent(Intent::Send(id));
    assert!(rx.try_recv().is_err());
    assert!(app.work.is_none());
    let _ = app.mcp_intent(Intent::Start(id));
    assert_eq!(app.capture_target, native::CaptureTarget::Window);
    let ticket = app.work.unwrap().0;
    let _ = app.update(Message::Closed(app.card.key.id));
    let pixels = RgbaImage::from_pixel(18, 17, Rgba([10, 11, 12, 255]));
    let _ = app.update(Message::Selected(ticket, Ok(Arc::new(pixels.clone()))));
    assert!(app.book.idle().is_ok() && app.jobs.is_empty());
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    assert!(matches!(app.mcp.as_ref().unwrap().stage, Stage::Preparing));
    let preview = Arc::new(Preview::encode([Ok(pixels.clone())]).unwrap());
    let _ = app.update(Message::AiPreview(id, Ok(preview)));
    let _ = app.mcp_intent(Intent::Send(id + 1));
    assert!(rx.try_recv().is_err());
    let _ = app.mcp_intent(Intent::Send(id));
    let files = rx.try_recv().unwrap().unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(image::load_from_memory(&files[0]).unwrap().to_rgba8(), pixels);
    assert!(app.mcp.is_none() && app.jobs.is_empty());
}

#[test]
fn mcp_ignores_stale_requests_and_never_reuses_approval() {
    let (_dir, mut app) = desktop();
    app.prefs.mcp_enabled = true;
    let (id, mut rx) = ask(&mut app, Tool::Screen);
    let _ = app.mcp_intent(Intent::Cancel(id));
    assert_eq!(rx.try_recv().unwrap(), Err(Failure::Cancelled));
    let (next, receiver) = ask(&mut app, Tool::Region);
    let _ = app.mcp_intent(Intent::Start(id));
    assert!(app.work.is_none());
    drop(receiver);
    let _ = app.mcp_intent(Intent::Start(next));
    assert!(app.work.is_none() && app.mcp.is_none());
    let (_, mut expired) = ask(&mut app, Tool::Region);
    let _ = app.tick(Instant::now() + Duration::from_secs(91));
    assert_eq!(expired.try_recv().unwrap(), Err(Failure::Expired));
    assert!(app.mcp.is_none());
}

#[test]
fn mcp_expired_history_cannot_be_shared() {
    let (_dir, mut app) = desktop();
    app.prefs.mcp_enabled = true;
    app.prefs.mcp_recent = true;
    assert_eq!(
        ask(&mut app, Tool::Latest).1.try_recv().unwrap(),
        Err(Failure::Unavailable)
    );
    capture_example(&mut app, Instant::now(), Capture::New {}, 15, 15);
    let (id, mut rx) = ask(&mut app, Tool::Latest);
    let _ = app.book.clear_history().unwrap();
    let _ = app.mcp_intent(Intent::Send(id));
    assert_eq!(rx.try_recv().unwrap(), Err(Failure::Cancelled));
}

#[test]
fn mcp_config_escapes_paths_and_has_no_network_listener() {
    let path = std::path::Path::new(r#"C:\Users\사용자 이름\SnapperDrop.exe"#);
    for client in [Client::Desktop, Client::Cursor, Client::Code] {
        let cfg: serde_json::Value = serde_json::from_str(&client.config(path).unwrap()).unwrap();
        let entry = &cfg.get("mcpServers").or_else(|| cfg.get("servers")).unwrap()["snapperdrop"];
        assert_eq!(entry["command"], path.to_str().unwrap());
        assert_eq!(entry["args"], serde_json::json!(["--mcp"]));
        assert!(entry.get("url").is_none());
    }
    let config = Client::Codex.config(path).unwrap();
    assert!(config.contains(r#"command = "C:\\Users\\사용자 이름\\SnapperDrop.exe""#));
    assert!(Client::Codex.config(std::path::Path::new("path\nbad")).is_none());
}
