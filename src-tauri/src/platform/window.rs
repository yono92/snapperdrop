use tauri::{webview::NewWindowResponse, App, Url, WebviewWindowBuilder};

/// 파일이나 주소를 끌어 놓아도 앱 외부 페이지가 창을 대체하지 않도록 한다.
pub fn local_page(url: &Url) -> bool {
    if !url.username().is_empty() || url.password().is_some() ||
        url.query().is_some() || url.fragment().is_some() ||
        !matches!(url.path(), "/" | "/index.html") {
        return false;
    }
    let origin = (url.scheme(), url.host_str(), url.port());
    if cfg!(all(debug_assertions, not(feature = "custom-protocol"))) &&
        origin == ("http", Some("127.0.0.1"), Some(1420)) {
        return true;
    }
    if cfg!(windows) {
        origin == ("http", Some("tauri.localhost"), None)
    } else {
        origin == ("tauri", Some("localhost"), None)
    }
}

pub fn open_card(app: &App, capture_first: bool) -> tauri::Result<()> {
    let config = app.config().app.windows.iter().find(|item| item.label == "card")
        .ok_or_else(|| std::io::Error::other("카드 창 설정이 없습니다"))?;
    WebviewWindowBuilder::from_config(app.handle(), config)?
        .visible(!capture_first)
        .focused(!capture_first)
        .accept_first_mouse(true)
        .on_navigation(local_page)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .build()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_only_allows_the_entry_document() {
        let allowed = |value: &str| local_page(&Url::parse(value).unwrap());
        let origin = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
        assert!(allowed(&format!("{origin}/")));
        assert!(allowed(&format!("{origin}/index.html")));
        for suffix in ["/index.html#url", "/?url=external", "/anything", ":8080/"] {
            assert!(!allowed(&format!("{origin}{suffix}")));
        }
        for uri in [
            "file:///other.html", "data:text/html,test", "https://example.test/",
            "http://tauri.localhost.example.test/", "http://evil@tauri.localhost/",
            "tauri://localhost.example.test/", "http://127.0.0.1:1421/",
        ] { assert!(!allowed(uri)); }
        assert_eq!(allowed("http://127.0.0.1:1420/"),
            cfg!(all(debug_assertions, not(feature = "custom-protocol"))));
    }
}
