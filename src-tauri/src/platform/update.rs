//! 공개가 승인된 채널 하나만 사용한다. 사진·경로·사용자 입력을 요청에 포함하지 않는다.
use crate::domain::update::{is_newer, Fault, Release, MAX_PACKAGE, TARGET};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use minisign_verify::{PublicKey, Signature};
use reqwest::{header, redirect, Client, Url};
use serde::Deserialize;
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tauri::{utils::{config::BundleType, platform::bundle_type}, AppHandle};
use tauri_plugin_updater::{Update, UpdaterExt};
use time::{format_description::well_known::Rfc3339, OffsetDateTime};

#[cfg(test)]
mod tests;

const MAX_FEED: u64 = 64 * 1024;
const ENDPOINT: &str = "/releases/latest/download/latest.json";
const ASSETS: &str = "release-assets.githubusercontent.com";

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    endpoint: String,
    pubkey: String,
    publisher: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    version: String,
    notes: String,
    pub_date: String,
    platforms: BTreeMap<String, Asset>,
    #[serde(default)]
    status: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset { url: String, signature: String }

fn decoded(value: &str) -> Result<String, Fault> {
    if value.is_empty() || value.len() > 8192 { return Err(Fault::Untrusted); }
    let bytes = STANDARD.decode(value).map_err(|_| Fault::Untrusted)?;
    String::from_utf8(bytes).map_err(|_| Fault::Untrusted)
}

fn signature(value: &str) -> Result<Signature, Fault> {
    Signature::decode(&decoded(value)?).map_err(|_| Fault::Untrusted)
}

fn filename(version: &str) -> String { format!("SnapperDrop_{version}_x64-setup.exe") }

// 이 검사는 반드시 Tauri가 서명과 신뢰 주석을 검증한 다음 호출한다.
fn bound(comment: &str, version: &str) -> Result<(), Fault> {
    let mut parts = comment.split('\t');
    let time = parts.next().and_then(|s| s.strip_prefix("timestamp:")).and_then(|s| s.parse::<u64>().ok());
    if time.is_none() || parts.next() != Some(format!("file:{}", filename(version)).as_str()) ||
        parts.next() != Some(format!("version:{version}").as_str()) || parts.next().is_some() {
        return Err(Fault::Untrusted);
    }
    Ok(())
}

fn safe_url(url: &Url) -> bool {
    url.scheme() == "https" && url.port_or_known_default() == Some(443)
        && url.username().is_empty() && url.password().is_none() && url.fragment().is_none()
}

impl Policy {
    pub fn configured(app: &AppHandle) -> Option<Self> {
        if !matches!(bundle_type(), Some(BundleType::Nsis)) { return None; }
        let policy: Policy = serde_json::from_str(env!("SNAPPER_UPDATE_POLICY")).ok()?;
        let raw = &policy.endpoint;
        let url = Url::parse(raw).ok()?;
        let host = url.domain()?;
        let repo = url.path().strip_suffix(ENDPOINT)?.strip_prefix('/')?;
        let parts: Vec<_> = repo.split('/').collect();
        if !safe_url(&url) || url.query().is_some() || url.as_str() != raw.as_str() || parts.len() != 2 ||
            parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')) ||
            repo.eq_ignore_ascii_case("yono92/snapperdrop") || host.ends_with('.') || !host.contains('.') ||
            policy.publisher.len() != 40 || !policy.publisher.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        if cfg!(feature = "update-production") {
            if host != "github.com" { return None; }
        } else if !cfg!(feature = "update-test") || host == "github.com" || host.ends_with(".github.com") ||
            host == "githubusercontent.com" || host.ends_with(".githubusercontent.com") { return None; }
        PublicKey::decode(&decoded(&policy.pubkey).ok()?).ok()?;
        let expected = json!({"pubkey":policy.pubkey,"endpoints":[policy.endpoint],
            "requireSignedVersion":true,"allowDowngrades":false,"windows":{"installMode":"passive"}});
        if app.config().plugins.0.get("updater") != Some(&expected) { return None; }
        Some(policy)
    }

    fn redirect(&self, url: &Url, file: &str) -> bool {
        if !safe_url(url) { return false; }
        let Ok(origin) = Url::parse(&self.endpoint) else { return false; };
        if origin.domain() == Some("github.com") && url.domain() == Some(ASSETS) {
            return url.path().starts_with("/github-production-release-asset-");
        }
        if origin.origin() != url.origin() || url.query().is_some() { return false; }
        let Some(root) = origin.path().strip_suffix(ENDPOINT) else { return false; };
        let prefix = format!("{root}/releases/download/v");
        let Some((version, name)) = url.path().strip_prefix(&prefix).and_then(|p| p.split_once('/'))
            else { return false; };
        name == file && semver::Version::parse(version).is_ok() &&
            (file == "latest.json" || file == filename(version))
    }

    fn parse(&self, current: &str, data: &[u8]) -> Result<Option<Release>, Fault> {
        if data.len() as u64 > MAX_FEED { return Err(Fault::InvalidRelease); }
        let mut feed: Feed = serde_json::from_slice(data).map_err(|_| Fault::InvalidRelease)?;
        if !feed.pub_date.ends_with('Z') || OffsetDateTime::parse(&feed.pub_date, &Rfc3339).is_err() ||
            feed.notes.trim().is_empty() || feed.notes.chars().count() > 2000 ||
            feed.notes.chars().any(|c| c.is_control() && c != '\n') || feed.platforms.is_empty() {
            return Err(Fault::InvalidRelease);
        }
        match feed.status.as_deref() {
            None | Some("published") => {}
            Some("withdrawn" | "rejected" | "prepared" | "verified" | "approved") => return Ok(None),
            _ => return Err(Fault::InvalidRelease),
        }
        if !is_newer(current, &feed.version)? { return Ok(None); }
        let Some(asset) = feed.platforms.remove(TARGET) else { return Ok(None); };
        let root = self.endpoint.strip_suffix(ENDPOINT).ok_or(Fault::Unsupported)?;
        let file = filename(&feed.version);
        if asset.url != format!("{root}/releases/download/v{}/{file}", feed.version) {
            return Err(Fault::InvalidRelease);
        }
        signature(&asset.signature)?;
        Ok(Some(Release {
            version:feed.version, notes:feed.notes, published:feed.pub_date,
            signature:asset.signature, url:asset.url,
        }))
    }
}

fn network(error: reqwest::Error) -> Fault {
    if error.is_timeout() { Fault::Timeout } else { Fault::Network }
}

fn next_size(current: u64, chunk: u64, limit: u64, total: Option<u64>) -> Result<u64, Fault> {
    current.checked_add(chunk).filter(|&n| n <= limit && total.is_none_or(|size| n <= size))
        .ok_or(Fault::InvalidRelease)
}

fn complete_size(actual: u64, total: Option<u64>) -> Result<(), Fault> {
    if actual == 0 || total.is_some_and(|size| size != actual) { Err(Fault::Network) } else { Ok(()) }
}

fn reserve(buffer: &mut Vec<u8>, additional: usize) -> Result<(), Fault> {
    buffer.try_reserve_exact(additional).map_err(|_| Fault::StorageFailed)
}

pub fn unchanged(original: &Release, latest: Result<Option<Release>, Fault>) -> Result<(), Fault> {
    if latest?.as_ref() == Some(original) { Ok(()) } else { Err(Fault::ReleaseChanged) }
}

impl Policy {
    // 네트워크 작업 전체에 제한 시간을 둔다. 취소로 future를 버리면 응답 스트림도 닫힌다.
    async fn read(
        &self, initial: &str, limit: u64, seconds: u64,
        mut progress: impl FnMut(u64, Option<u64>) -> bool + Send,
    ) -> Result<Vec<u8>, Fault> {
        let transfer = async {
            let client = Client::builder().https_only(true).no_proxy()
                .redirect(redirect::Policy::none()).referer(false)
                .user_agent("SnapperDrop-Updater").build().map_err(network)?;
            let mut url = Url::parse(initial).map_err(|_| Fault::InvalidRelease)?;
            let file = initial.rsplit('/').next().ok_or(Fault::InvalidRelease)?;
            for hop in 0..=5 {
                let mut response = client.get(url.clone())
                    .header(header::CACHE_CONTROL, "no-cache, no-store")
                    .header(header::ACCEPT_ENCODING, "identity")
                    .send().await.map_err(network)?;
                if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                    let target = response.headers().get(header::LOCATION)
                        .and_then(|value| value.to_str().ok())
                        .and_then(|location| url.join(location).ok())
                        .ok_or(Fault::InvalidRelease)?;
                    if hop == 5 || !self.redirect(&target, file) { return Err(Fault::InvalidRelease); }
                    url = target;
                    continue;
                }
                if response.status() != reqwest::StatusCode::OK { return Err(Fault::Network); }
                let total = response.content_length();
                if total.is_some_and(|n| n > limit || n == 0) { return Err(Fault::InvalidRelease); }
                let mut buffer = Vec::new();
                if let Some(size) = total { reserve(&mut buffer, size as usize)?; }
                let mut previous = 0;
                while let Some(chunk) = response.chunk().await.map_err(network)? {
                    let received = next_size(buffer.len() as u64, chunk.len() as u64, limit, total)?;
                    if received > buffer.capacity() as u64 {
                        let extra = (limit as usize - buffer.len()).min(chunk.len().max(1024 * 1024));
                        reserve(&mut buffer, extra)?;
                    }
                    buffer.extend_from_slice(&chunk);
                    if previous == 0 || received - previous >= 512 * 1024 || total == Some(received) {
                        if !progress(received, total) { return Err(Fault::StaleAttempt); }
                        previous = received;
                    }
                }
                complete_size(buffer.len() as u64, total)?;
                return Ok(buffer);
            }
            Err(Fault::InvalidRelease)
        };
        tokio::time::timeout(Duration::from_secs(seconds), transfer).await.map_err(|_| Fault::Timeout)?
    }

    pub async fn latest(&self, app: &AppHandle) -> Result<Option<Release>, Fault> {
        let data = self.read(&self.endpoint, MAX_FEED, 15, |_, _| true).await?;
        let offer = self.parse(&app.package_info().version.to_string(), &data)?;
        if let Some(release) = &offer { restore(app, release)?; }
        Ok(offer)
    }

    pub async fn download(
        &self, app: &AppHandle, release: &Release,
        progress: impl FnMut(u64, Option<u64>) -> bool + Send,
    ) -> Result<Vec<u8>, Fault> {
        let update = restore(app, release)?;
        let version = release.version.clone();
        let bytes = self.read(&release.url, MAX_PACKAGE, 900, progress).await?;
        tauri::async_runtime::spawn_blocking(move || {
            verify(&update, &version, &bytes)?;
            Ok(bytes)
        }).await.map_err(|_| Fault::Untrusted)?
    }

    pub async fn revalidate(
        &self, app: &AppHandle, release: &Release, bytes: Arc<Vec<u8>>,
    ) -> Result<Update, Fault> {
        unchanged(release, self.latest(app).await)?;
        let update = restore(app, release)?;
        let version = release.version.clone();
        tauri::async_runtime::spawn_blocking(move || {
            verify(&update, &version, bytes.as_slice())?;
            Ok(update)
        }).await.map_err(|_| Fault::Untrusted)?
    }
}

fn restore(app: &AppHandle, release: &Release) -> Result<Update, Fault> {
    let data = json!({
        "version":release.version, "notes":release.notes, "pub_date":release.published,
        "platforms":{ (TARGET): { "url":release.url, "signature":release.signature } }
    });
    // 기본 종료 정리를 여기서 실행하면 설치기가 시작되지 못한 경우에도 트레이가 사라진다.
    // 예약 및 전달 기한 기록은 앱이 먼저 수행한다. 재실행은 NSIS 한 곳에서 담당한다.
    let update = app.updater_builder().target(TARGET).no_proxy().clear_installer_args()
        .on_before_exit(|| {}).restart_after_install(true)
        .build().map_err(|_| Fault::Unsupported)?
        .restore_update(data).map_err(|_| Fault::InvalidRelease)?.ok_or(Fault::ReleaseChanged)?;
    if update.version != release.version || update.target != TARGET ||
        update.download_url.as_str() != release.url.as_str() || update.signature != release.signature {
        return Err(Fault::InvalidRelease);
    }
    Ok(update)
}

fn verify(update: &Update, version: &str, bytes: &[u8]) -> Result<(), Fault> {
    if !bytes.starts_with(b"MZ") || bytes.len() as u64 > MAX_PACKAGE { return Err(Fault::InvalidRelease); }
    update.verify(bytes).map_err(|_| Fault::Untrusted)?;
    bound(signature(&update.signature)?.trusted_comment(), version)
}

pub fn install(update: Update, bytes: &[u8]) -> Result<(), Fault> {
    // Windows에서는 성공 시 현재 프로세스를 끝낸다. 반환하면 성공으로 간주하지 않는다.
    update.install(bytes).map_err(|_| Fault::InstallFailed)?;
    Err(Fault::InstallFailed)
}
