//! 업데이트 메타데이터와 파일은 이 상태 안에만 둔다. 카드에는 Snapshot만 직렬화한다.
use semver::Version;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod schedule_tests;

pub const TARGET: &str = "windows-x86_64-nsis";
pub const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Idle, Checking, Current, Available, Downloading, Ready, Rechecking, Installing, Failed, Updated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Fault {
    Forbidden, InvalidRequest, Unsupported, Busy, StaleAttempt,
    Network, Timeout, StorageFailed, InvalidRelease, Untrusted, ReleaseChanged,
    InstallFailed, RestartFailed,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub signature: String,
    pub published: String,
}

pub fn is_newer(current: &str, version: &str) -> Result<bool, Fault> {
    let current = Version::parse(current).map_err(|_| Fault::InvalidRelease)?;
    let next = Version::parse(version).map_err(|_| Fault::InvalidRelease)?;
    if [next.major, next.minor, next.patch].iter().any(|n| *n > 65535) {
        return Err(Fault::InvalidRelease);
    }
    Ok(next.pre.is_empty() && next.build.is_empty() && next > current)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub seq: u64,
    pub phase: Phase,
    pub current_version: String,
    pub enabled: bool,
    pub attempt_id: Option<String>,
    pub next_version: Option<String>,
    pub notes: Option<String>,
    pub received_bytes: u64,
    pub total_bytes: Option<u64>,
    pub error: Option<Fault>,
}

#[derive(Clone, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    pub enabled: bool,
    // 최초 동의 직후의 명시적인 null과 잘린 설정 파일에서 누락된 필드를 구분한다.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub last_attempt_utc: Option<u64>,
}

pub struct Schedule {
    pub prefs: Preferences,
    last_monotonic: Option<std::time::Instant>,
}

impl Schedule {
    pub fn new(prefs: Preferences) -> Self { Self { prefs, last_monotonic: None } }

    pub fn toggle(&mut self, enabled: bool) { self.prefs.enabled = enabled; }

    // UTC 초로 재실행과 절전 복귀를 처리한다. 시계가 뒤로 가면 중복 요청을 보류한다.
    pub fn due(&self, utc: u64, now: std::time::Instant) -> Option<Preferences> {
        if !self.prefs.enabled { return None; }
        if let Some(last) = self.prefs.last_attempt_utc {
            let elapsed = utc.checked_sub(last)?;
            let running = self.last_monotonic.map(|t| now.saturating_duration_since(t).as_secs()).unwrap_or(0);
            if elapsed.max(running) < 86_400 { return None; }
        }
        Some(Preferences { enabled:true, last_attempt_utc:Some(utc) })
    }

    pub fn record(&mut self, prefs: Preferences, now: std::time::Instant) {
        self.prefs = prefs;
        self.last_monotonic = Some(now);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Restart {
    pub expected_version: String,
    pub previous_version: String,
}

pub struct Transfer {
    pub ticket: u64,
    pub release: Release,
}

pub struct Approval {
    pub transfer: Transfer,
    pub bytes: Arc<Vec<u8>>,
}

pub struct Engine {
    state: Snapshot,
    ticket: u64,
    offer: Option<Release>,
    bytes: Option<Arc<Vec<u8>>>,
}

impl Engine {
    pub fn new(version: &str, enabled: bool) -> Self {
        Self {
            state: Snapshot {
                seq: 1, phase: Phase::Idle, enabled, current_version: version.to_owned(),
                attempt_id: None, next_version: None, notes: None, error: None,
                received_bytes: 0, total_bytes: None,
            },
            ticket: 0, offer: None, bytes: None,
        }
    }

    pub fn snapshot(&self) -> Snapshot { self.state.clone() }
    pub fn phase(&self) -> Phase { self.state.phase }
    pub fn seq(&self) -> u64 { self.state.seq }

    fn advance(&mut self, phase: Phase) -> u64 {
        self.state.seq += 1;
        self.state.phase = phase;
        self.state.error = None;
        self.ticket = self.state.seq;
        self.ticket
    }

    fn clear(&mut self) {
        self.offer = None;
        self.bytes = None;
        self.state.attempt_id = None;
        self.state.next_version = None;
        self.state.notes = None;
        self.state.received_bytes = 0;
        self.state.total_bytes = None;
    }

    fn renew(&mut self) {
        let id = self.advance(Phase::Available);
        self.state.attempt_id = Some(format!("u{id}"));
        self.state.received_bytes = 0;
        self.state.total_bytes = None;
        self.bytes = None;
    }

    pub fn fail(&mut self, error: Fault) {
        self.clear();
        self.advance(Phase::Failed);
        self.state.error = Some(error);
    }

    pub fn restored(&mut self, restart: &Restart) {
        if self.phase() != Phase::Idle { return; }
        if restart.expected_version == self.state.current_version &&
            is_newer(&restart.previous_version, &restart.expected_version) == Ok(true) {
            self.advance(Phase::Updated);
        } else { self.fail(Fault::RestartFailed); }
    }

    pub fn preference(&mut self, enabled: bool, error: Option<Fault>) {
        self.state.enabled = enabled;
        if error.is_some() || self.state.error == Some(Fault::StorageFailed) && self.phase() != Phase::Failed {
            self.state.error = error;
        }
        self.state.seq += 1;
    }

    pub fn can_check(&self) -> bool {
        matches!(self.phase(), Phase::Idle | Phase::Current | Phase::Available | Phase::Failed | Phase::Updated)
    }

    pub fn check(&mut self) -> Option<u64> {
        if !self.can_check() { return None; }
        self.clear();
        Some(self.advance(Phase::Checking))
    }

    pub fn checked(&mut self, ticket: u64, result: Result<Option<Release>, Fault>) -> bool {
        if self.ticket != ticket || self.phase() != Phase::Checking { return false; }
        match result {
            Ok(Some(release)) => {
                self.state.next_version = Some(release.version.clone());
                self.state.notes = Some(release.notes.clone());
                self.offer = Some(release);
                self.renew();
            }
            Ok(None) => { self.advance(Phase::Current); }
            Err(error) => self.fail(error),
        }
        true
    }

    fn require(&self, id: &str) -> Result<(), Fault> {
        if self.state.attempt_id.as_deref() != Some(id) { return Err(Fault::StaleAttempt); }
        Ok(())
    }

    pub fn download(&mut self, id: &str) -> Result<Transfer, Fault> {
        self.require(id)?;
        if self.phase() != Phase::Available { return Err(Fault::Busy); }
        let release = self.offer.clone().ok_or(Fault::StaleAttempt)?;
        Ok(Transfer { ticket: self.advance(Phase::Downloading), release })
    }

    pub fn cancel(&mut self, id: &str) -> Result<(), Fault> {
        self.require(id)?;
        if !matches!(self.phase(), Phase::Ready | Phase::Downloading) { return Err(Fault::Busy); }
        self.renew();
        Ok(())
    }

    pub fn progress(&mut self, ticket: u64, received: u64, total: Option<u64>) -> bool {
        if self.ticket != ticket || self.phase() != Phase::Downloading ||
            received < self.state.received_bytes || received > MAX_PACKAGE ||
            total.is_some_and(|size| size > MAX_PACKAGE || received > size) ||
            self.state.total_bytes.is_some() && self.state.total_bytes != total { return false; }
        self.state.received_bytes = received;
        self.state.total_bytes = total;
        self.state.seq += 1;
        true
    }

    pub fn downloaded(&mut self, ticket: u64, result: Result<Vec<u8>, Fault>) -> bool {
        if self.ticket != ticket || self.phase() != Phase::Downloading { return false; }
        match result {
            Ok(bytes) => {
                let size = bytes.len() as u64;
                if size == 0 || !self.progress(ticket, size, Some(size)) {
                    self.fail(Fault::InvalidRelease);
                } else {
                    self.bytes = Some(Arc::new(bytes));
                    self.advance(Phase::Ready);
                }
            }
            Err(error) => self.fail(error),
        }
        true
    }

    pub fn recheck(&mut self, id: &str) -> Result<Approval, Fault> {
        self.require(id)?;
        if self.phase() != Phase::Ready { return Err(Fault::Busy); }
        let release = self.offer.clone().ok_or(Fault::StaleAttempt)?;
        let bytes = self.bytes.clone().ok_or(Fault::StaleAttempt)?;
        let transfer = Transfer { ticket: self.advance(Phase::Rechecking), release };
        Ok(Approval { transfer, bytes })
    }

    pub fn rechecked(&mut self, ticket: u64, decision: Result<(), Fault>) -> bool {
        if self.phase() != Phase::Rechecking || self.ticket != ticket { return false; }
        match decision {
            Ok(()) => { self.advance(Phase::Installing); }
            Err(Fault::Busy) => {
                let id = self.advance(Phase::Ready);
                self.state.attempt_id = Some(format!("u{id}"));
                self.state.error = Some(Fault::Busy);
            }
            Err(error) => self.fail(error),
        }
        true
    }
}
