//! Consent belongs to a single local call, never to the latest image on disk.
use super::*;
use crate::mcp::{Failure, Request, Tool, LIMIT_BYTES};
use image::{codecs::png::PngEncoder, ImageEncoder, RgbaImage};

#[derive(Clone, Copy)]
pub(super) enum Client {
    Codex,
    Desktop,
    Cursor,
    Code,
}

impl Client {
    pub fn config(self, path: &std::path::Path) -> Option<String> {
        let executable = path.to_str()?;
        // Use a JSON-escaped string for a TOML basic string. All control characters in a
        // path are rejected so no newline or table header can enter the configuration.
        if executable.chars().any(char::is_control) {
            return None;
        }
        let command = serde_json::to_string(executable).ok()?;
        let entry = serde_json::json!({"command":executable,"args":["--mcp"]});
        let value = match self {
            Self::Codex => return Some(format!("[mcp_servers.snapperdrop]\ncommand = {command}\nargs = [\"--mcp\"]\ntool_timeout_sec = 100\n")),
            Self::Desktop | Self::Cursor => serde_json::json!({"mcpServers":{"snapperdrop":entry}}),
            Self::Code => serde_json::json!({"servers":{"snapperdrop":{"type":"stdio","command":executable,"args":["--mcp"]}}}),
        };
        serde_json::to_string_pretty(&value).ok()
    }
}

#[derive(Clone, Copy)]
pub(super) enum Intent {
    Enabled(bool),
    Recent(bool),
    Groups(bool),
    Video(bool),
    Sound(u64, bool),
    PrepareVideo(u64, bool),
    Play(u64),
    Copy(Client),
    Start(u64),
    Send(u64),
    Cancel(u64),
}

pub(super) struct Preview {
    // Image controls and wire data share exactly the same encoded pixels.
    pub images: Vec<Arc<[u8]>>,
}

impl Preview {
    pub(super) fn encode(input: impl IntoIterator<Item = Result<RgbaImage, Code>>) -> Result<Self, Code> {
        let mut images = Vec::new();
        let mut remaining = LIMIT_BYTES;
        for pixels in input {
            let pixels = pixels?;
            if pixels.width() == 0 || pixels.height() == 0 || images.len() == LIMIT {
                return Err(Code::InvalidSelection);
            }
            let pixels = if pixels.width().max(pixels.height()) > 1920 {
                image::DynamicImage::ImageRgba8(pixels)
                    .thumbnail(1920, 1920)
                    .into_rgba8()
            } else {
                pixels
            };
            let mut png = Vec::new();
            PngEncoder::new(&mut png)
                .write_image(
                    &pixels,
                    pixels.width(),
                    pixels.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|_| Code::StorageFailed)?;
            remaining = remaining
                .checked_sub(png.len())
                .ok_or(Code::CompositionTooLarge)?;
            images.push(Arc::from(png));
        }
        if images.is_empty() {
            return Err(Code::InvalidSelection);
        }
        Ok(Self { images })
    }
}

pub(super) enum Stage {
    Ask,
    VideoAsk(bool),
    VideoReview(
        Arc<crate::storage::video::Review>,
        Vec<iced::widget::image::Handle>,
    ),
    Selecting(u64),
    Preparing,
    Review(Arc<Preview>, Vec<iced::widget::image::Handle>),
}

pub(super) struct Pending {
    pub request: Request,
    pub stage: Stage,
    source: Option<(String, u32)>,
    video: Option<(Arc<crate::storage::video::Movie>, u32, u32)>,
}

impl Pending {
    fn valid(&self, app: &Trial, now: Instant) -> bool {
        self.request.live(now)
            && self.request.tool.allowed(&app.prefs)
            && self.video.as_ref().is_none_or(|(file, a, b)| {
                app.video
                    .movie
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, file))
                    && (*a, *b) == (app.video.start, app.video.end)
                    && file.verify().is_ok()
            })
            && self.source.as_ref().is_none_or(|(id, revision)| {
                app.book
                    .snapshot(now)
                    .jobs
                    .first()
                    .is_some_and(|j| j.id == *id && j.revision == *revision)
            })
    }
}

impl Trial {
    pub(super) fn mcp_request(&mut self, result: Result<Request, ()>) -> Task<Message> {
        let Ok(req) = result else {
            self.mcp_failed = true;
            return Task::none();
        };
        let now = Instant::now();
        let tool = req.tool;
        if !req.live(now) {
            return Task::none();
        }
        if self.fixtures || !tool.allowed(&self.prefs) {
            req.respond(Err(Failure::Denied));
            return Task::none();
        }
        if self.mcp.is_some()
            || self.video.busy()
            || self.work.is_some()
            || self.book.idle().is_err()
            || self.card.active.is_some()
            || self.card.gesture.is_some()
            || self.menu_open
            || self.popup.is_some()
            || self.recording.is_some()
            || self.binding.is_some()
            || self.tools.pin.is_some()
            || !(self.card.phase == Phase::Dormant
                || (self.card.phase == Phase::Ready
                    && (matches!(self.page, Page::Main | Page::Folded | Page::Settings | Page::Ai)
                        || (tool == Tool::Video && self.page == Page::Video))))
        {
            req.respond(Err(Failure::Busy));
            return Task::none();
        }
        let id = req.id;
        let mut pending = Pending {
            request: req,
            stage: Stage::Ask,
            source: None,
            video: None,
        };
        if tool == Tool::Video {
            // A request only targets an MP4 and range already visible to the user.
            let Some(movie) = self.video.movie.clone().filter(|movie| {
                self.page == Page::Video && !self.video.setup && movie.format != crate::storage::video::Format::Gif && movie.verify().is_ok()
            }) else {
                pending.request.respond(Err(Failure::Unavailable));
                return Task::none();
            };
            pending.video = Some((movie, self.video.start, self.video.end));
            pending.stage = Stage::VideoAsk(false);
            self.notice = "";
        }
        let mut prep = Task::none();
        if tool.recent() {
            let snapshot = self.book.snapshot(now);
            let Some(job) = snapshot.jobs.first().filter(|j| !j.photos.is_empty()) else {
                pending.request.respond(Err(Failure::Unavailable));
                return Task::none();
            };
            let start = if tool == Tool::Latest {
                job.photos.len() - 1
            } else {
                0
            };
            let files = job.photos[start..]
                .iter()
                .map(|p| self.book.thumbnail(&job.id, &p.id, now))
                .collect::<Result<Vec<_>, _>>();
            let Ok(files) = files else {
                pending.request.respond(Err(Failure::Unavailable));
                return Task::none();
            };
            pending.source = Some((job.id.clone(), job.revision));
            pending.stage = Stage::Preparing;
            prep = work::background(
                move || Preview::encode(files.into_iter().map(|(f, i)| f.original(i))).map(Arc::new),
                move |r| Message::AiPreview(id, r),
            );
        }
        self.mcp = Some(pending);
        Task::batch([self.show(Page::AiRequest), prep])
    }

    pub(super) fn dismiss_mcp(&mut self, why: Failure) {
        if let Some(pending) = self.mcp.take() {
            pending.request.respond(Err(why));
        }
    }

    pub(super) fn mcp_expired(&self, now: Instant) -> bool {
        self.mcp
            .as_ref()
            .is_some_and(|p| !matches!(p.stage, Stage::Selecting(_)) && !p.valid(self, now))
    }

    pub(super) fn mcp_selected(
        &mut self,
        ticket: u64,
        pixels: Result<Arc<RgbaImage>, Code>,
    ) -> Task<Message> {
        // A transient AI capture must never enter history, automatic archives or the clipboard.
        self.book.abort(ticket);
        self.work = None;
        let Ok(pixels) = pixels else {
            self.dismiss_mcp(if matches!(pixels, Err(Code::Cancelled)) {
                Failure::Cancelled
            } else {
                Failure::Unavailable
            });
            self.status = self.lang.cancelled();
            return self.show(Page::Main);
        };
        if !self.mcp.as_ref().is_some_and(|p| p.valid(self, Instant::now())) {
            self.dismiss_mcp(Failure::Expired);
            return self.show(Page::Main);
        }
        let pending = self.mcp.as_mut().unwrap();
        pending.stage = Stage::Preparing;
        let id = pending.request.id;
        let prepare = work::background(
            move || Preview::encode([Arc::try_unwrap(pixels).map_err(|_| Code::CaptureFailed)]).map(Arc::new),
            move |r| Message::AiPreview(id, r),
        );
        Task::batch([self.show(Page::AiRequest), prepare])
    }

    pub(super) fn mcp_preview(&mut self, id: u64, result: Result<Arc<Preview>, Code>) -> Task<Message> {
        let Some(p) = self.mcp.as_ref() else {
            return Task::none();
        };
        if p.request.id != id || self.page != Page::AiRequest || !matches!(p.stage, Stage::Preparing) {
            return Task::none();
        }
        if !p.valid(self, Instant::now()) {
            return self.show(Page::Main);
        }
        match result {
            Ok(data) => {
                let handles = data
                    .images
                    .iter()
                    .map(|png| iced::widget::image::Handle::from_bytes(png.to_vec()))
                    .collect();
                self.mcp.as_mut().unwrap().stage = Stage::Review(data, handles);
                Task::none()
            }
            Err(code) => {
                self.dismiss_mcp(if code == Code::CompositionTooLarge {
                    Failure::TooLarge
                } else {
                    Failure::Unavailable
                });
                self.status = self.lang.ai_failed();
                self.show(Page::Main)
            }
        }
    }

    pub(super) fn mcp_clip(
        &mut self,
        id: u64,
        result: Result<Arc<crate::storage::video::Review>, Code>,
    ) -> Task<Message> {
        let Some(p) = self
            .mcp
            .as_mut()
            .filter(|p| p.request.id == id && p.video.is_some() && matches!(p.stage, Stage::Preparing))
        else {
            return Task::none();
        };
        if !p.request.live(Instant::now()) {
            return self.show(Page::Video);
        }
        match result {
            Ok(review) => {
                let Ok(handles) = review
                    .frames
                    .iter()
                    .map(|(_, data)| video::still(data))
                    .collect::<Result<Vec<_>, _>>()
                else {
                    self.dismiss_mcp(Failure::Unavailable);
                    self.status = self.lang.ai_failed();
                    return self.show(Page::Video);
                };
                p.stage = Stage::VideoReview(review, handles);
            }
            Err(code) => {
                self.notice = if code == Code::CompositionTooLarge {
                    self.lang.video_limit()
                } else {
                    self.lang.ai_failed()
                };
                p.stage = Stage::VideoAsk(false);
            }
        }
        Task::none()
    }
    pub(super) fn mcp_intent(&mut self, action: Intent) -> Task<Message> {
        use Intent::*;
        if self.page == Page::Ai && !self.fixtures {
            let mut next = self.prefs;
            match action {
                Enabled(value) => {
                    next.mcp_enabled = value;
                    if !value {
                        next.mcp_recent = false;
                        next.mcp_groups = false;
                        next.mcp_video = false;
                    }
                }
                Video(value) if next.mcp_enabled => next.mcp_video = value,
                Recent(value) if next.mcp_enabled => {
                    next.mcp_recent = value;
                    if !value {
                        next.mcp_groups = false;
                    }
                }
                Groups(value) if next.mcp_enabled && next.mcp_recent => next.mcp_groups = value,
                Copy(client) => {
                    if let Some(config) = std::env::current_exe().ok().and_then(|path| client.config(&path)) {
                        self.notice = self.lang.ai_copied();
                        return iced::clipboard::write(config);
                    }
                    self.notice = self.lang.ai_failed();
                    return Task::none();
                }
                _ => return Task::none(),
            }
            if next.save(self.settings_file.as_deref()).is_ok() {
                self.prefs = next;
                if !next.mcp_enabled {
                    self.mcp_failed = false;
                }
                self.notice = self.lang.saved();
            } else {
                self.notice = self.lang.ai_save_failed();
            }
            return Task::none();
        }
        let Some(p) = self.mcp.as_ref() else {
            return Task::none();
        };
        if self.page != Page::AiRequest || !p.valid(self, Instant::now()) {
            return self.show(Page::Main);
        }
        let id = p.request.id;
        match action {
            Cancel(key) if id == key => {
                return self.show(if p.video.is_some() {
                    Page::Video
                } else {
                    Page::Main
                })
            }
            Sound(key, on) if key == id && matches!(p.stage, Stage::VideoAsk(_)) => {
                self.mcp.as_mut().unwrap().stage = Stage::VideoAsk(on);
            }
            PrepareVideo(key, clip) if key == id => {
                let Stage::VideoAsk(sound) = p.stage else {
                    return Task::none();
                };
                let Some((movie, from, to)) = p.video.clone() else {
                    return Task::none();
                };
                self.mcp.as_mut().unwrap().stage = Stage::Preparing;
                self.notice = "";
                return work::background(
                    move || crate::storage::video::share(&movie, from, to, clip, sound),
                    move |r| Message::AiClip(id, r),
                );
            }
            Play(key) if key == id => {
                if let Stage::VideoReview(review, _) = &p.stage {
                    if let Some(clip) = &review.clip {
                        if crate::storage::video::play(clip).is_err() {
                            self.notice = self.lang.video_missing();
                        }
                    }
                }
            }
            Start(key) if id == key && matches!(p.stage, Stage::Ask) && !p.request.tool.recent() => {
                let target = match p.request.tool {
                    Tool::Window => native::CaptureTarget::Window,
                    Tool::Screen => native::CaptureTarget::Screen,
                    _ => native::CaptureTarget::Area,
                };
                let task = self.start_capture(false, target);
                if let Some((ticket, work::Kind::Capture)) = self.work {
                    self.mcp.as_mut().unwrap().stage = Stage::Selecting(ticket);
                    return task;
                }
                self.dismiss_mcp(Failure::Busy);
                return self.show(Page::Main);
            }
            Send(key) if id == key => {
                if let Stage::VideoReview(review, _) = &p.stage {
                    if review.clip.as_ref().is_some_and(|c| c.verify().is_err()) {
                        return self.show(Page::Video);
                    }
                    p.request.respond(Ok(review.payload()));
                    self.mcp = None;
                    return self.show(Page::Video);
                }
                if let Stage::Review(data, _) = &p.stage {
                    let images = data.images.iter().map(|png| png.to_vec()).collect();
                    p.request.respond(Ok(images));
                    self.mcp = None;
                    self.status = "";
                    return self.show(Page::Main);
                }
            }
            _ => {}
        }
        Task::none()
    }
}
