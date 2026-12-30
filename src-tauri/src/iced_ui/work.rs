//! 화면 스레드는 예약과 반영만 처리한다. 선택·PNG 처리·클립보드 쓰기는 잠금 밖에서 실행한다.
use super::*;
use iced::futures::channel::oneshot;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Capture,
    Copy,
    Remove,
    Compose,
}
pub(super) type ResultData = Result<Option<Arc<Store>>, Code>;

fn background<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, Code> + Send + 'static,
    finish: impl Fn(Result<T, Code>) -> Message + Send + 'static,
) -> Task<Message> {
    let (tx, rx) = oneshot::channel();
    let _ = std::thread::Builder::new().name("snapper-work".into()).spawn(move || {
        let _ = tx.send(job());
    });
    Task::perform(async move { rx.await.unwrap_or(Err(Code::StorageFailed)) }, finish)
}

fn save(id: u64, job: impl FnOnce() -> ResultData + Send + 'static) -> Task<Message> {
    background(job, move |result| Message::Completed(id, result))
}

#[cfg(windows)]
fn copy_image(files: &Store, index: usize) -> Result<(), Code> {
    let image = files.original(index)?;
    let (width, height) = image.dimensions();
    arboard::Clipboard::new()
        .and_then(|mut target| {
            target.set_image(arboard::ImageData {
                width: width as usize,
                height: height as usize,
                bytes: image.into_raw().into(),
            })
        })
        .map_err(|_| Code::ClipboardFailed)
}

#[cfg(not(windows))]
fn copy_image(_: &Store, _: usize) -> Result<(), Code> {
    Err(Code::ClipboardFailed)
}

impl Trial {
    pub(super) fn capture(&mut self, append: bool) -> Task<Message> {
        if self.fixtures || self.work.is_some() || self.card.active.is_some() {
            return Task::none();
        }
        let mode = if append {
            let Some(job) = &self.job else { return Task::none() };
            Capture::Append { job_id: job.id.clone(), revision: job.revision }
        } else {
            Capture::New {}
        };
        let Ok(id) = self.book.begin_capture(mode, Instant::now()) else {
            self.status = "캡처를 시작하지 못했습니다. 다시 시도하세요.";
            return Task::none();
        };
        self.work = Some((id, Kind::Capture));
        self.deferred = None;
        if self.card.phase == Phase::Dormant {
            return self.select(id);
        }
        self.capture_after_close = Some(id);
        if self.card.request_close() {
            return window::close(self.card.key.id);
        }
        Task::none()
    }

    pub(super) fn select(&self, id: u64) -> Task<Message> {
        if !self.book.selecting(id) || self.card.phase != Phase::Dormant {
            return Task::none();
        }
        background(
            || {
                #[cfg(windows)]
                {
                    native::selection::select().map(Arc::new)
                }
                #[cfg(not(windows))]
                {
                    Err(Code::AreaUnavailable)
                }
            },
            move |r| Message::Selected(id, r),
        )
    }

    pub(super) fn selected(
        &mut self,
        id: u64,
        response: Result<Arc<image::RgbaImage>, Code>,
    ) -> Task<Message> {
        if self.work != Some((id, Kind::Capture)) || !self.book.selecting(id) {
            return Task::none();
        }
        let image = match response {
            Ok(image) => image,
            Err(code) => return self.complete_work(id, Err(code)),
        };
        let parent = match self.book.prepare_capture(id, Instant::now()) {
            Ok(data) => data,
            Err(code) => return self.complete_work(id, Err(code)),
        };
        let root = self.root.clone();
        save(id, move || {
            let pixels = Arc::try_unwrap(image).map_err(|_| Code::CaptureFailed)?;
            let files = Store::captured(&root, parent.as_deref(), pixels)?;
            Ok(Some(Arc::new(files)))
        })
    }

    pub(super) fn file_action(&mut self, index: usize, remove: bool) -> Task<Message> {
        if self.fixtures {
            return Task::none();
        }
        let Some(job) = &self.job else { return Task::none() };
        let Some(photo) = job.photos.get(index) else { return Task::none() };
        let now = Instant::now();
        let reserved = if remove {
            self.book.edit(&job.id, job.revision, &photo.id, now)
        } else {
            self.book.copy(&job.id, job.revision, &photo.id, now)
        };
        let Ok((id, files, i)) = reserved else {
            self.status = "이미지의 보관 시간이 지났습니다.";
            return self.show(Page::Main);
        };
        self.work = Some((id, if remove { Kind::Remove } else { Kind::Copy }));
        let root = self.root.clone();
        save(id, move || {
            if remove {
                files.without(&root, i).map(|s| s.map(Arc::new))
            } else {
                copy_image(&files, i)?;
                Ok(None)
            }
        })
    }

    pub(super) fn compose(&mut self, draft: crate::domain::composition::Draft) -> Task<Message> {
        let (id, source, plan) = match self.book.compose(draft, Instant::now()) {
            Ok(parts) => parts,
            Err(code) => {
                self.status = editor::error(code);
                return Task::none();
            }
        };
        self.work = Some((id, Kind::Compose));
        self.status = "편집 내용을 적용하고 있습니다.";
        let root = self.root.clone();
        save(id, move || source.composed(&root, &plan).map(|s| Some(Arc::new(s))))
    }

    pub(super) fn complete_work(&mut self, id: u64, response: ResultData) -> Task<Message> {
        let Some((ticket, kind)) = self.work else { return Task::none() };
        if ticket != id {
            return Task::none();
        }
        let now = Instant::now();
        self.work = None;
        let result = response.and_then(|files| {
            let commit = match kind {
                Kind::Capture => {
                    if let Some(data) = &files {
                        let size = data.dimensions().last().copied().ok_or(Code::StorageFailed)?;
                        self.book.commit_capture(id, data.clone(), size, now)
                    } else {
                        Err(Code::StorageFailed)
                    }
                }
                Kind::Remove => self.book.commit_edit(id, files.clone(), now),
                Kind::Compose => {
                    if let Some(data) = &files {
                        self.book.commit_composition(id, data.clone(), now)
                    } else {
                        Err(Code::StorageFailed)
                    }
                }
                Kind::Copy => self.book.abort(id).ok_or(Code::StaleJob),
            };
            if commit.is_err() {
                if let Some(data) = files {
                    let _ = data.release(&[], now);
                }
            }
            commit
        });
        if result.is_err() {
            self.book.abort(id);
        }
        self.status = match result {
            Ok(_) => match kind {
                Kind::Capture => "",
                Kind::Remove => "선택한 이미지를 목록에서 뺐습니다.",
                Kind::Copy => "클립보드에 복사했습니다.",
                Kind::Compose => "편집한 이미지를 복사하거나 드래그하세요.",
            },
            Err(Code::DisplayChanged) => "화면 설정이 바뀌었습니다. 다시 캡처하세요.",
            Err(Code::WindowFailed) => "캡처할 창을 다시 선택하세요.",
            Err(Code::AreaUnavailable) => "이 캡처 방식은 현재 사용할 수 없습니다.",
            Err(Code::PermissionDenied) => "캡처가 허용되지 않았습니다.",
            Err(Code::InvalidSelection) if kind == Kind::Capture => "캡처할 범위를 다시 선택하세요.",
            Err(Code::ClipboardFailed) => "복사하지 못했습니다. 다시 시도하세요.",
            Err(Code::Cancelled) => "캡처를 취소했습니다.",
            Err(Code::StaleJob) => "이미지의 보관 시간이 지났습니다.",
            Err(Code::StorageFailed) => "이미지를 저장하지 못했습니다.",
            Err(code) if kind == Kind::Compose => editor::error(code),
            Err(_) if kind == Kind::Capture => "캡처하지 못했습니다. 다시 시도하세요.",
            Err(_) => "변경 내용을 적용하지 못했습니다. 다시 시도하세요.",
        };
        if kind == Kind::Compose && matches!(result, Err(code) if code != Code::StaleJob) {
            return Task::none();
        }
        self.show(Page::Main)
    }
}
