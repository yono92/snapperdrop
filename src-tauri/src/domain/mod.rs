use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub mod lease;
pub mod composition;
pub mod launch;
pub mod region;
#[cfg(all(windows, target_arch = "x86_64"))]
pub mod update;
#[cfg(test)]
mod tests;

use lease::FileLease;

pub const JOB_TTL: Duration = Duration::from_secs(600);
pub const LIMIT: usize = 5;

#[derive(Serialize, Debug, Copy, Clone, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Code {
    Forbidden,
    Busy,
    StaleJob,
    InvalidSelection,
    CompositionTooLarge,
    BundleFull,
    Cancelled,
    FileUnavailable,
    StorageFailed,
    DragFailed,
    PermissionDenied,
    AreaUnavailable,
    DisplayChanged,
    PixelAlignment,
    CaptureFailed,
    ClipboardFailed,
    WindowFailed,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    pub id: String,
    pub width_px: u32,
    pub height_px: u32,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: String,
    pub revision: u32,
    pub photos: Vec<Photo>,
    pub expires_at: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<composition::Output>,
}

#[derive(Deserialize, Debug, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind { Single, Bundle }

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Selection {
    pub job_id: String,
    pub revision: u32,
    pub kind: Kind,
    pub photo_ids: Vec<String>,
}

// 네이티브 카드의 위치를 현재 화면에 표시한 작업 버전에 귀속한다.
// 이후 Book::drag가 IPC와 동일한 규칙으로 소속과 순서를 다시 검증한다.
#[cfg(any(feature = "shell-iced", test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragTarget {
    Photo(usize),
    Bundle,
}

#[cfg(any(feature = "shell-iced", test))]
impl DragTarget {
    pub fn selection(self, job: &Job) -> Result<Selection, Code> {
        let (kind, photo_ids) = match self {
            Self::Photo(i) => {
                let photo = job.photos.get(i).ok_or(Code::InvalidSelection)?;
                (Kind::Single, vec![photo.id.clone()])
            }
            Self::Bundle if job.photos.len() >= 2 && job.result.is_none() => {
                (Kind::Bundle, job.photos.iter().map(|p| p.id.clone()).collect())
            }
            Self::Bundle => return Err(Code::InvalidSelection),
        };
        Ok(Selection { job_id: job.id.clone(), revision: job.revision, kind, photo_ids })
    }
}

#[derive(Deserialize, Debug)]
#[serde(tag = "mode", rename_all = "lowercase", rename_all_fields = "camelCase", deny_unknown_fields)]
pub enum Capture {
    New {},
    Append { job_id: String, revision: u32 },
}

#[derive(Debug, Copy, Clone, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Outcome { Dropped, Cancelled, Failed }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub seq: u64,
    pub active_job_id: Option<String>,
    pub jobs: Vec<Job>,
    pub busy: bool,
}

struct Work<T> {
    job: Job,
    expires: Instant,
    data: T,
    leases: Vec<FileLease>,
    // 결과만 표시하는 동안 원본은 한 세대만 숨겨 둔다. 두 세대의 전달 기한은 별개다.
    source: Option<Box<Work<T>>>,
}

impl<T> Work<T> {
    fn new(job: Job, expires: Instant, data: T) -> Self {
        let leases = vec![FileLease::default(); job.photos.len()];
        Self { job, expires, data, leases, source:None }
    }

    fn index(&self, id: &str) -> Result<usize, Code> {
        self.job.photos.iter().position(|p| p.id == id).ok_or(Code::InvalidSelection)
    }
}

enum Operation {
    Compose { job_id:String, revision:u32, size:(u32,u32), output:composition::Output },
    Capture { mode: Capture, preparing: bool },
    Drag { job_id: String, indices: Vec<usize>, active: bool },
    Edit { job_id: String, index: usize },
    Copy,
}

// T는 앱에서는 불변 PNG 세트의 참조, 단위 시험에서는 정수다.
// 이 계층에서는 창, 파일, 클립보드에 접근하지 않는다.
pub struct Book<T> {
    seq: u64,
    jobs: VecDeque<Work<T>>,
    active: Option<String>,
    pending: Option<(u64, Operation)>,
    retired: Vec<Work<T>>,
    installing: bool,
    quitting: bool,
    activity: u64,
}

fn expires_at() -> u64 {
    (SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() + JOB_TTL)
        .as_millis() as u64
}

impl<T: Clone> Book<T> {
    pub fn new() -> Self {
        Self { seq: 1, jobs: VecDeque::new(), active: None, pending: None, retired: vec![],
            installing: false, quitting: false, activity: 0 }
    }

    #[cfg(any(debug_assertions, test))]
    pub fn add_fixtures(&mut self, data: T, sizes: &[(u32, u32)]) -> Result<(), Code> {
        if !self.jobs.is_empty() || !(1..=LIMIT).contains(&sizes.len()) {
            return Err(Code::InvalidSelection);
        }
        let job = Job {
            id: "fixture".into(),
            revision: 1,
            result: None,
            expires_at: expires_at(),
            photos: sizes.iter().enumerate().map(|(i, &(width_px, height_px))| Photo {
                id: format!("sample-{i}"), width_px, height_px,
            }).collect(),
        };
        self.active = Some(job.id.clone());
        self.jobs.push_front(Work::new(job, Instant::now() + JOB_TTL, data));
        Ok(())
    }

    fn bump(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    pub fn idle(&self) -> Result<(), Code> {
        if self.pending.is_some() || self.installing || self.quitting { Err(Code::Busy) } else { Ok(()) }
    }

    pub fn begin_quit(&mut self) -> Result<(), Code> {
        self.idle()?;
        self.quitting = true;
        Ok(())
    }

    pub fn installing(&self) -> bool { self.installing }

    pub fn idle_revision(&self) -> Result<u64, Code> {
        self.idle()?;
        Ok(self.activity)
    }

    // 승인 시점과 설치 직전 사이에 촬영을 시작하고 취소한 경우도 감지한다.
    pub fn reserve_install(&mut self, expected: u64) -> Result<u64, Code> {
        if self.idle_revision()? != expected { return Err(Code::Busy); }
        self.installing = true;
        Ok(self.bump())
    }

    pub fn install_holds(&self, now: Instant) -> Result<Vec<(T, Vec<Duration>)>, Code> {
        if !self.installing { return Err(Code::Busy); }
        Ok(self.jobs.iter().chain(self.retired.iter())
            .flat_map(|work| std::iter::once(work).chain(work.source.as_deref())).map(|w| {
            (w.data.clone(), w.leases.iter().map(|lease| lease.remaining(now)).collect())
        }).collect())
    }

    pub fn cancel_install(&mut self) -> u64 {
        self.installing = false;
        self.bump()
    }

    fn reserve(&mut self, op: Operation) -> u64 {
        let id = self.bump();
        self.activity = id;
        self.pending = Some((id, op));
        id
    }

    fn operation(&self, id: u64) -> Result<&Operation, Code> {
        match &self.pending {
            Some((n, op)) if *n == id => Ok(op),
            _ => Err(Code::StaleJob),
        }
    }

    pub fn abort(&mut self, id: u64) -> Option<u64> {
        if matches!(self.operation(id).ok()?, Operation::Drag { .. }) { return None; }
        self.pending = None;
        Some(self.bump())
    }

    pub fn snapshot(&self, now: Instant) -> Snapshot {
        let jobs: Vec<_> = self.jobs.iter().filter(|w| now < w.expires)
            .map(|w| w.job.clone()).collect();
        let active_job_id = self.active.clone().filter(|id| jobs.iter().any(|j| j.id == *id))
            .or_else(|| jobs.first().map(|j| j.id.clone()));
        Snapshot { seq: self.seq, active_job_id, jobs, busy: self.idle().is_err() }
    }

    fn current(&self, id: &str, revision: u32, now: Instant) -> Result<&Work<T>, Code> {
        self.idle()?;
        if self.active.as_deref() != Some(id) { return Err(Code::StaleJob); }
        self.jobs.iter().find(|w| w.job.id == id && w.job.revision == revision && now < w.expires)
            .ok_or(Code::StaleJob)
    }

    fn drop_at(&mut self, index: usize) {
        if let Some(old) = self.jobs.remove(index) {
            if self.active.as_ref() == Some(&old.job.id) {
                self.active = self.jobs.front().map(|w| w.job.id.clone());
            }
            self.retired.push(old);
        }
    }

    pub fn expire(&mut self, now: Instant) -> Option<u64> {
        // 비동기 작업이 확보한 파일은 완료 시점까지 유지한다. 조회는 즉시 만료를 적용한다.
        if self.idle().is_err() { return None; }
        let before = self.jobs.len();
        while self.jobs.back().is_some_and(|w| now >= w.expires) {
            self.drop_at(self.jobs.len() - 1);
        }
        (before != self.jobs.len()).then(|| self.bump())
    }

    pub fn take_retired(&mut self, now: Instant) -> Vec<(T, Vec<Duration>)> {
        if self.installing { return vec![]; }
        self.retired.drain(..).flat_map(|mut w| {
            let source = w.source.take();
            std::iter::once(w).chain(source.map(|s| *s))
        }).map(|w| {
            let holds = w.leases.iter().map(|l| l.remaining(now)).collect();
            (w.data, holds)
        }).collect()
    }

    pub fn close(&mut self, now: Instant) -> Vec<(T, Vec<Duration>)> {
        self.pending = None;
        self.active = None;
        self.retired.extend(self.jobs.drain(..));
        self.take_retired(now)
    }

    pub fn thumbnail(&self, id: &str, photo: &str, now: Instant) -> Result<(T, usize), Code> {
        let w = self.jobs.iter().find(|w| w.job.id == id && now < w.expires)
            .ok_or(Code::StaleJob)?;
        Ok((w.data.clone(), w.index(photo)?))
    }

    pub fn show_recent(&mut self, id: Option<&str>, now: Instant) -> Result<u64, Code> {
        self.idle()?;
        self.expire(now);
        self.active = match id {
            Some(id) if self.jobs.iter().any(|w| w.job.id == id) => Some(id.to_owned()),
            Some(_) => return Err(Code::StaleJob),
            None => self.jobs.front().map(|w| w.job.id.clone()),
        };
        Ok(self.bump())
    }

    pub fn forget(&mut self, job: &str, rev: u32, now: Instant) -> Result<u64, Code> {
        self.current(job, rev, now)?;
        let index = self.jobs.iter().position(|w| w.job.id == job).ok_or(Code::StaleJob)?;
        self.drop_at(index);
        self.activity = self.bump();
        Ok(self.activity)
    }

    pub fn begin_capture(&mut self, mode: Capture, now: Instant) -> Result<u64, Code> {
        self.idle()?;
        self.expire(now);
        if let Capture::Append { job_id, revision } = &mode {
            let work = self.current(job_id, *revision, now)?;
            if work.source.is_some() { return Err(Code::InvalidSelection); }
            if work.job.photos.len() >= LIMIT {
                return Err(Code::BundleFull);
            }
        }
        Ok(self.reserve(Operation::Capture { mode, preparing: false }))
    }

    pub fn selecting(&self, id: u64) -> bool {
        matches!(self.operation(id), Ok(Operation::Capture { preparing: false, .. }))
    }

    pub fn prepare_capture(&mut self, id: u64, now: Instant) -> Result<Option<T>, Code> {
        let parent = match self.operation(id)? {
            Operation::Capture { mode: Capture::New {}, preparing: false } => None,
            Operation::Capture { mode: Capture::Append { job_id, revision }, preparing: false } => {
                Some(self.jobs.iter().find(|w| w.job.id == *job_id && w.job.revision == *revision
                    && now < w.expires).ok_or(Code::StaleJob)?.data.clone())
            }
            _ => return Err(Code::StaleJob),
        };
        if let Some((_, Operation::Capture { preparing, .. })) = &mut self.pending {
            *preparing = true;
        }
        Ok(parent)
    }

    pub fn commit_capture(
        &mut self, id: u64, data: T, size: (u32, u32), now: Instant,
    ) -> Result<u64, Code> {
        if size.0 == 0 || size.1 == 0 { return Err(Code::CaptureFailed); }
        let mut job = match self.operation(id)? {
            Operation::Capture { mode: Capture::New {}, preparing: true } => Job {
                id: format!("j{id}"), revision: 0, photos: vec![], expires_at: 0, result:None,
            },
            Operation::Capture { mode: Capture::Append { job_id, revision }, preparing: true } => {
                let idx = self.jobs.iter().position(|w| w.job.id == *job_id &&
                    w.job.revision == *revision && now < w.expires).ok_or(Code::StaleJob)?;
                let previous = self.jobs[idx].job.clone();
                self.drop_at(idx);
                previous
            }
            _ => return Err(Code::StaleJob),
        };
        job.revision += 1;
        job.expires_at = expires_at();
        job.photos.push(Photo { id: format!("p{id}"), width_px: size.0, height_px: size.1 });
        self.active = Some(job.id.clone());
        self.jobs.push_front(Work::new(job, now + JOB_TTL, data));
        if self.jobs.len() > LIMIT { self.drop_at(LIMIT); }
        self.pending = None;
        Ok(self.bump())
    }

    pub fn copy(&mut self, job: &str, rev: u32, photo: &str, now: Instant)
        -> Result<(u64, T, usize), Code> {
        let w = self.current(job, rev, now)?;
        let (data, idx) = (w.data.clone(), w.index(photo)?);
        Ok((self.reserve(Operation::Copy), data, idx))
    }

    pub fn edit(&mut self, job: &str, rev: u32, photo: &str, now: Instant)
        -> Result<(u64, T, usize), Code> {
        let w = self.current(job, rev, now)?;
        if w.source.is_some() { return Err(Code::InvalidSelection); }
        let (data, index) = (w.data.clone(), w.index(photo)?);
        let token = self.reserve(Operation::Edit { job_id: job.to_owned(), index });
        Ok((token, data, index))
    }

    pub fn commit_edit(&mut self, ticket: u64, updated: Option<T>, now: Instant) -> Result<u64, Code> {
        let Operation::Edit { job_id, index } = self.operation(ticket)? else {
            return Err(Code::StaleJob);
        };
        let slot = self.jobs.iter().position(|w| w.job.id == *job_id && w.expires > now)
            .ok_or(Code::StaleJob)?;
        let old = &self.jobs[slot];
        let mut job = old.job.clone();
        let expires = old.expires;
        job.photos.remove(*index);
        job.revision += 1;
        if job.photos.is_empty() != updated.is_none() { return Err(Code::StorageFailed); }
        self.drop_at(slot);
        if let Some(data) = updated {
            self.active = Some(job.id.clone());
            self.jobs.insert(slot, Work::new(job, expires, data));
        }
        self.pending = None;
        Ok(self.bump())
    }

    pub fn drag(&mut self, req: Selection, now: Instant) -> Result<(u64,T,Vec<usize>),Code> {
        let w = self.current(&req.job_id, req.revision, now)?;
        let indices = match req.kind {
            Kind::Single if req.photo_ids.len() == 1 => vec![w.index(&req.photo_ids[0])?],
            Kind::Bundle if req.photo_ids.len() >= 2 && req.photo_ids.len() == w.job.photos.len()
                && w.job.photos.iter().zip(&req.photo_ids).all(|(p,id)| p.id == *id) =>
                (0..req.photo_ids.len()).collect(),
            _ => return Err(Code::InvalidSelection),
        };
        let data = w.data.clone();
        let w = self.jobs.iter_mut().find(|w| w.job.id == req.job_id).ok_or(Code::StaleJob)?;
        for &index in &indices { w.leases[index].acquire(); }
        let ticket = self.reserve(Operation::Drag {
            job_id: req.job_id, indices: indices.clone(), active: false,
        });
        Ok((ticket, data, indices))
    }

    pub fn activate_drag(&mut self, id: u64) -> bool {
        if let Some((n, Operation::Drag { active, .. })) = &mut self.pending {
            if *n == id && !*active { *active = true; return true; }
        }
        false
    }

    pub fn finish_drag(&mut self, id: u64, result: Outcome, now: Instant) -> Option<u64> {
        let Some((n, Operation::Drag { job_id, indices, active })) = &self.pending else {
            return None;
        };
        if *n != id || (!*active && result != Outcome::Failed) { return None; }
        let w = self.jobs.iter_mut().find(|w| w.job.id == *job_id)?;
        for &i in indices { w.leases[i].release(result, now); }
        self.pending = None;
        Some(self.bump())
    }
}
