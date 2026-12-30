//! 결과의 크기, 위치와 소속은 화면이 보낸 좌표와 별도로 원본에서 계산한다.
use super::{Book, Code, Job, Operation, Photo, Work, LIMIT};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[cfg(test)]
mod tests;

const MAX_SIDE: u32 = 32_768;
const MAX_PIXELS: u64 = 48_000_000;
pub(crate) const MAX_MARKS: usize = 32;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Output { Annotated, Combined }

#[derive(Debug, Copy, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout { Single, Vertical, Horizontal }

#[derive(Debug, Copy, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool { Mask, Arrow }

#[derive(Debug, Copy, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub kind: Tool,
    pub x1: u32,
    pub y1: u32,
    pub x2: u32,
    pub y2: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub job_id: String,
    pub revision: u32,
    pub layout: Layout,
    pub photo_ids: Vec<String>,
    pub marks: Vec<Mark>,
}

#[derive(Debug)]
pub struct Placement {
    pub index: usize,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    pub parts: Vec<Placement>,
    pub marks: Vec<Mark>,
}

impl Plan {
    pub fn checked(job: &Job, draft: Draft) -> Result<Self,Code> {
        Self::build(job, draft, false)
    }

    #[cfg(feature = "shell-iced")]
    pub(crate) fn preview(job: &Job, draft: Draft) -> Result<Self,Code> {
        Self::build(job, draft, true)
    }

    fn build(job: &Job, draft: Draft, preview: bool) -> Result<Self,Code> {
        if job.id != draft.job_id || job.revision != draft.revision || job.result.is_some() {
            return Err(Code::StaleJob);
        }
        if draft.marks.len() > MAX_MARKS || !(1..=LIMIT).contains(&job.photos.len()) {
            return Err(Code::InvalidSelection);
        }
        let single = draft.layout == Layout::Single;
        let indices = if single {
            if (!preview && draft.marks.is_empty()) || draft.photo_ids.len() != 1 { return Err(Code::InvalidSelection); }
            vec![job.photos.iter().position(|p| p.id == draft.photo_ids[0]).ok_or(Code::InvalidSelection)?]
        } else {
            if draft.photo_ids.len() < 2 || draft.photo_ids.len() != job.photos.len()
                || job.photos.iter().zip(&draft.photo_ids).any(|(photo,id)| photo.id != *id) {
                return Err(Code::InvalidSelection);
            }
            (0..job.photos.len()).collect()
        };

        let mut parts = Vec::with_capacity(indices.len());
        let (mut width,mut height) = (0u32,0u32);
        for index in indices {
            let p = &job.photos[index];
            if p.width_px == 0 || p.height_px == 0 { return Err(Code::InvalidSelection); }
            let x = if draft.layout == Layout::Horizontal { width } else { 0 };
            let y = if draft.layout == Layout::Vertical { height } else { 0 };
            width = width.max(x.checked_add(p.width_px).ok_or(Code::CompositionTooLarge)?);
            height = height.max(y.checked_add(p.height_px).ok_or(Code::CompositionTooLarge)?);
            if width > MAX_SIDE || height > MAX_SIDE || u64::from(width)*u64::from(height) > MAX_PIXELS {
                return Err(Code::CompositionTooLarge);
            }
            parts.push(Placement { index, x, y, width:p.width_px, height:p.height_px });
        }
        let mut covered = 0u64;
        for mark in &draft.marks {
            if mark.x1.max(mark.x2) > width || mark.y1.max(mark.y2) > height {
                return Err(Code::InvalidSelection);
            }
            let dx = u64::from(mark.x1.abs_diff(mark.x2));
            let dy = u64::from(mark.y1.abs_diff(mark.y2));
            match mark.kind {
                Tool::Mask => {
                    if dx == 0 || dy == 0 { return Err(Code::InvalidSelection); }
                    covered += dx * dy;
                    if covered > MAX_PIXELS*4 { return Err(Code::CompositionTooLarge); }
                }
                Tool::Arrow if dx*dx + dy*dy < 4 => return Err(Code::InvalidSelection),
                Tool::Arrow => {}
            }
        }
        Ok(Self {width,height,parts,marks:draft.marks})
    }
}

impl<T: Clone> Book<T> {
    pub fn compose(&mut self, draft: Draft, now: Instant) -> Result<(u64,T,Plan),Code> {
        let work = self.current(&draft.job_id, draft.revision, now)?;
        let plan = Plan::checked(&work.job, draft)?;
        let op = Operation::Compose {
            job_id:work.job.id.clone(), revision:work.job.revision,
            size:(plan.width,plan.height),
            output:if plan.parts.len() == 1 { Output::Annotated } else { Output::Combined },
        };
        let source = work.data.clone();
        Ok((self.reserve(op),source,plan))
    }

    pub fn commit_composition(&mut self, ticket:u64, data:T, now:Instant) -> Result<u64,Code> {
        let Operation::Compose { job_id, revision, size, output } = self.operation(ticket)? else {
            return Err(Code::StaleJob);
        };
        let slot = self.jobs.iter().position(|w| w.job.id == *job_id && w.job.revision == *revision
            && w.source.is_none() && now < w.expires).ok_or(Code::StaleJob)?;
        let old = &self.jobs[slot];
        let job = Job {
            id:job_id.clone(),
            revision:revision.checked_add(1).ok_or(Code::StaleJob)?,
            photos:vec![Photo { id:format!("r{ticket}"), width_px:size.0, height_px:size.1 }],
            expires_at:old.job.expires_at, result:Some(*output),
        };
        let replacement = Work::new(job,old.expires,data);
        let source = std::mem::replace(&mut self.jobs[slot],replacement);
        self.jobs[slot].source = Some(Box::new(source));
        self.pending = None;
        Ok(self.bump())
    }

    pub fn restore_source(&mut self, job_id:&str, revision:u32, now:Instant) -> Result<u64,Code> {
        self.current(job_id,revision,now)?;
        let next = revision.checked_add(1).ok_or(Code::StaleJob)?;
        let work = self.jobs.iter_mut().find(|w| w.job.id==job_id).ok_or(Code::StaleJob)?;
        let mut source = work.source.take().ok_or(Code::InvalidSelection)?;
        source.job.revision = next;
        let result = std::mem::replace(work,*source);
        self.retired.push(result);
        self.activity = self.bump();
        Ok(self.activity)
    }
}
