use super::{card, work, Code, Message, Page, Trial};
use crate::{
    domain::Capture,
    platform::local_tools,
    storage::{exports, scroll},
};
use iced::{window, Size, Task};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Pin,
    Ocr,
    Join,
    #[cfg(any(windows, target_os = "linux"))]
    Scroll,
    #[cfg(any(windows, target_os = "linux"))]
    Record,
    Keep,
    Folder,
}

#[derive(Default)]
pub(super) struct State {
    pub pin: Option<Pin>,
    pub closing_pin: Option<window::Id>,
    #[cfg(any(windows, target_os = "linux"))]
    pub series: Option<crate::storage::series::Output>,
}

pub(super) struct Pin {
    pub id: window::Id,
    pub image: iced::widget::image::Handle,
    pub source: String,
    pub revision: u32,
}

impl Trial {
    pub(super) fn unpin(&mut self) -> Task<Message> {
        let Some(pin) = self.tools.pin.take() else {
            return Task::none();
        };
        self.tools.closing_pin = Some(pin.id);
        window::close(pin.id)
    }

    pub(super) fn tool(&mut self, action: Action) -> Task<Message> {
        use Action::*;
        if self.work.is_some() || self.card.active.is_some() {
            return Task::none();
        }
        self.status = "";
        match action {
            Keep => {
                let mut next = self.prefs;
                next.keep_captures = !next.keep_captures;
                if next.save(self.settings_file.as_deref()).is_ok() {
                    self.prefs = next;
                    self.status = self.lang.saved();
                } else {
                    self.status = self.lang.save_failed();
                }
                return Task::none();
            }
            Folder => {
                if exports::folder(self.settings_file.as_deref())
                    .and_then(|p| local_tools::open_folder(&p))
                    .is_err()
                {
                    self.status = self.lang.storage_failed();
                }
                return Task::none();
            }
            #[cfg(any(windows, target_os = "linux"))]
            Record | Scroll => {
                #[cfg(target_os = "linux")]
                if super::native::wayland() {
                    return Task::none();
                }
                use crate::storage::series::Output;
                self.tools.series = Some(if action == Record {
                    let Ok(folder) = exports::folder(self.settings_file.as_deref()) else {
                        self.status = self.lang.storage_failed();
                        return Task::none();
                    };
                    Output::Gif(folder)
                } else {
                    Output::Scroll
                });
                let task = self.capture(false);
                if self.work.is_none() {
                    self.tools.series = None;
                }
                return task;
            }
            Pin if self.tools.pin.is_some() => return self.unpin(),
            _ => {}
        }
        let Some(job) = self.job.as_ref() else {
            return Task::none();
        };
        let Some(last) = job.photos.last() else {
            return Task::none();
        };
        let now = Instant::now();
        match action {
            Pin => {
                if self.tools.closing_pin.is_some() {
                    return Task::none();
                }
                let Some(image) = self.thumbnails.last() else {
                    return Task::none();
                };
                let scale = (600.0 / last.width_px as f32)
                    .min(400.0 / last.height_px as f32)
                    .min(1.);
                let mut settings = card::settings(1);
                settings.size = Size::new(
                    (last.width_px as f32 * scale).max(130.),
                    (last.height_px as f32 * scale).max(48.) + 32.,
                );
                settings.position = window::Position::Centered;
                let (id, open) = window::open(settings);
                self.tools.pin = Some(self::Pin {
                    id,
                    image: image.clone(),
                    source: job.id.clone(),
                    revision: job.revision,
                });
                open.discard()
            }
            Ocr => {
                let Ok((ticket, files, index)) = self.book.copy(&job.id, job.revision, &last.id, now) else {
                    self.status = self.lang.expired();
                    return Task::none();
                };
                self.work = Some((ticket, work::Kind::Copy));
                self.status = self.lang.reading_text();
                work::background(
                    move || local_tools::ocr(&files, index),
                    move |r| Message::Text(ticket, r),
                )
            }
            Join if job.photos.len() > 1 => {
                let Ok((files, _)) = self.book.thumbnail(&job.id, &last.id, now) else {
                    return Task::none();
                };
                let Ok(ticket) = self.book.begin_capture(Capture::New {}, now) else {
                    return Task::none();
                };
                self.work = Some((ticket, work::Kind::Capture));
                self.status = self.lang.applying();
                work::background(
                    move || {
                        let mut output = files.original(0)?;
                        for i in 1..files.dimensions().len() {
                            output = scroll::join(output, files.original(i)?)?;
                        }
                        Ok(Arc::new(output))
                    },
                    move |result| Message::Recorded(ticket, result.map(Some)),
                )
            }
            _ => Task::none(),
        }
    }

    pub(super) fn finish_text(&mut self, id: u64, result: Result<String, Code>) -> Task<Message> {
        if self.work != Some((id, work::Kind::Copy)) {
            return Task::none();
        }
        self.work = None;
        self.book.abort(id);
        let task = self.show(Page::Tools);
        match result {
            Ok(text) => {
                self.status = self.lang.text_copied();
                task.chain(iced::clipboard::write(text))
            }
            Err(code) => {
                self.status = match code {
                    Code::AreaUnavailable => self.lang.ocr_missing(),
                    Code::InvalidSelection => self.lang.ocr_empty(),
                    _ => self.lang.copy_failed(),
                };
                task
            }
        }
    }
}
