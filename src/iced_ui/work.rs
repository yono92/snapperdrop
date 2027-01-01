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

pub(super) fn background<T: Send + 'static>(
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

impl Trial {
    pub(super) fn capture(&mut self, append: bool) -> Task<Message> {
        self.start_capture(append, native::CaptureTarget::Area)
    }

    pub(super) fn start_capture(
        &mut self,
        append: bool,
        target: native::CaptureTarget,
    ) -> Task<Message> {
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
            self.status = self.lang.capture_start();
            return Task::none();
        };
        self.work = Some((id, Kind::Capture));
        self.capture_target = target;
        #[cfg(windows)]
        {
            self.windows.recover_at = None;
        }
        self.deferred = None;
        let unpin = self.unpin();
        if self.card.phase == Phase::Dormant {
            return unpin.chain(self.select(id));
        }
        self.capture_after_close = Some(id);
        if self.card.request_close() {
            return unpin.chain(self.close_card());
        }
        unpin
    }

    pub(super) fn select(&mut self, id: u64) -> Task<Message> {
        // Both windows must acknowledge closure before reading the screen.
        if self.tools.closing_pin.is_some() {
            self.capture_after_close = Some(id);
            return Task::none();
        }
        #[cfg(test)]
        if self.desktop.is_none() {
            // State-machine tests inject Selected. Never open a picker on the user's desktop.
            return Task::none();
        }
        if !self.book.selecting(id) || self.card.phase != Phase::Dormant {
            return Task::none();
        }
        if self.video.session.as_ref().is_some_and(|s|s.id==id){return self.video_select();}
        #[cfg(any(windows, target_os = "linux"))]
        if let Some(output) = self.tools.series.take() {
            return background(
                move || native::record(output).map(|image| image.map(Arc::new)),
                move |result| Message::Recorded(id, result),
            );
        }
        let lang = self.lang;
        let target = self.capture_target;
        background(
            move || native::select(lang, target).map(Arc::new),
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
        if self.mcp.as_ref().is_some_and(|pending| {
            matches!(pending.stage, ai::Stage::Selecting(t) if t == id)
        }) {
            return self.mcp_selected(id, response);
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
        let keep = self.prefs.keep_captures;
        let settings = self.settings_file.clone();
        background(move || {
            let pixels = Arc::try_unwrap(image).map_err(|_| Code::CaptureFailed)?;
            let files = Store::captured(&root, parent.as_deref(), pixels)?;
            let failed = keep && files.archive_last(settings.as_deref()).is_err();
            Ok((Arc::new(files), failed))
        }, move |result| match result {
            Ok((files,failed)) => Message::SavedCapture(id,Ok(Some(files)),failed),
            Err(code) => Message::Completed(id,Err(code)),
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
            self.status = self.lang.expired();
            return self.show(Page::Main);
        };
        self.work = Some((id, if remove { Kind::Remove } else { Kind::Copy }));
        let root = self.root.clone();
        save(id, move || {
            if remove {
                files.without(&root, i).map(|s| s.map(Arc::new))
            } else {
                native::copy_image(&files, i)?;
                Ok(None)
            }
        })
    }

    pub(super) fn compose(&mut self, draft: crate::domain::composition::Draft) -> Task<Message> {
        let (id, source, plan) = match self.book.compose(draft, Instant::now()) {
            Ok(parts) => parts,
            Err(code) => {
                self.status = editor::error(self.lang, code);
                return Task::none();
            }
        };
        self.work = Some((id, Kind::Compose));
        self.status = self.lang.applying();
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
                Kind::Remove => self.lang.removed(),
                Kind::Copy => self.lang.copied(),
                Kind::Compose => self.lang.edited(),
            },
            Err(Code::DisplayChanged) => self.lang.display_changed(),
            Err(Code::WindowFailed) => self.lang.window_failed(),
            #[cfg(target_os = "linux")]
            Err(Code::AreaUnavailable) if native::wayland() => self.lang.portal_area(),
            #[cfg(target_os = "linux")]
            Err(Code::ClipboardFailed) if native::wayland() => self.lang.portal_copy(),
            Err(Code::AreaUnavailable) => self.lang.unavailable(),
            Err(Code::PermissionDenied) => self.lang.denied(),
            Err(Code::InvalidSelection) if kind == Kind::Capture => self.lang.invalid_area(),
            Err(Code::ClipboardFailed) => self.lang.copy_failed(),
            Err(Code::Cancelled) => self.lang.cancelled(),
            Err(Code::StaleJob) => self.lang.expired(),
            Err(Code::StorageFailed) => self.lang.storage_failed(),
            Err(code) if kind == Kind::Compose => editor::error(self.lang, code),
            Err(_) if kind == Kind::Capture => self.lang.capture_failed(),
            Err(_) => self.lang.change_failed(),
        };
        #[cfg(unix)]
        if self.card.phase == Phase::Ready && std::mem::take(&mut self.pending_settings) {
            return self.handle_signal(Signal::Settings);
        }
        if kind == Kind::Compose && matches!(result, Err(code) if code != Code::StaleJob) {
            return Task::none();
        }
        self.show(Page::Main)
    }
}
