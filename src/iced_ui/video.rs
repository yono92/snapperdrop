use super::*;
use crate::storage::{
    exports,
    video::{self, Movie, Options, Rate, Session, Stage},
};
use native::CaptureTarget;

#[derive(Clone, Copy)]
pub(super) enum Intent {
    Open,
    Pick(CaptureTarget),
    Start,
    Pause,
    Stop,
    Continue,
    Cancel,
    Rate(Rate),
    Quality(Rate),
    #[cfg(target_os = "linux")]
    Crop(Option<[u8; 4]>),
    Clicks,
    Cursor,
    Navigation,
    Effects,
    Style(video::effects::Style),
    Mic,
    System,
    #[cfg(windows)]
    Device(usize),
    Recent,
    New,
    Play,
    Folder,
    Original,
    Refresh,
    Output(video::Format),
    Encoding(video::Mode),
    Trim(video::Format),
    From(u32),
    To(u32),
    Seek(u32),
}
#[derive(Clone)]
pub(super) enum Event {
    #[cfg(windows)]
    Devices(usize, u64, Result<Vec<(String, String)>, Code>),
    Done(u64, Result<Arc<Movie>, Code>),
    Protected(u64, bool),
    Edited(u64, Result<Arc<Movie>, Code>),
    Still(u64, Result<Arc<[u8]>, Code>),
}
#[derive(Default)]
pub(super) struct State {
    pub session: Option<Arc<Session>>,
    pub confirm: bool,
    quit: bool,
    pub movie: Option<Arc<Movie>>,
    pub original: Option<Arc<Movie>>,
    pub still: Option<iced::widget::image::Handle>,
    #[cfg(target_os = "linux")]
    pub crop: Option<[u8; 4]>,
    pub clicks: bool,
    pub cursor: bool,
    pub navigation: bool,
    pub effects: bool,
    #[cfg(windows)]
    pub devices: [Vec<(String, String)>; 2],
    #[cfg(windows)]
    pub refresh_devices: [u64; 2],
    pub mic: bool,
    pub system: bool,
    pub setup: bool,
    pub editing: bool,
    pub start: u32,
    pub end: u32,
    pub seek: u32,
    pub request: u64,
    pub preparing: bool,
}
impl State {
    // Milliseconds, including the last legal position. Trim intervals must stay non-empty.
    pub(super) fn time_range(&self, intent: Intent, length: u32) -> Option<(u32, u32, u32)> {
        if length == 0 || self.start >= self.end || self.end > length {
            return None;
        }
        match intent {
            Intent::Seek(_) => Some((self.seek.min(length - 1), 0, length - 1)),
            Intent::From(_) => Some((self.start, 0, self.end - 1)),
            Intent::To(_) => Some((self.end, self.start + 1, length)),
            _ => None,
        }
    }
}
pub(super) fn still(png: &[u8]) -> Result<iced::widget::image::Handle, Code> {
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|_| Code::VideoEncoder)?
        .into_rgba8();
    Ok(iced::widget::image::Handle::from_rgba(
        image.width(),
        image.height(),
        image.into_raw(),
    ))
}
impl State {
    pub fn reset_options(&mut self) {
        #[cfg(target_os = "linux")]
        {
            self.crop = None;
        }
        self.clicks = false;
        self.navigation = false;
        self.cursor = false;
        self.effects = false;
        #[cfg(windows)]
        {
            self.devices = Default::default();
            self.refresh_devices.iter_mut().for_each(|i| *i += 1);
        }
        self.mic = false;
        self.system = false;
    }
    pub fn busy(&self) -> bool {
        self.session.is_some() || self.editing
    }
    fn install(&mut self, movie: Arc<Movie>) {
        self.still = still(&movie.poster).ok();
        self.start = 0;
        self.end = millis(movie.duration);
        self.seek = 0;
        self.request += 1;
        self.preparing = false;
        self.movie = Some(movie);
        self.setup = false;
    }
}
pub(super) fn millis(d: Duration) -> u32 {
    d.as_millis().min(u128::from(u32::MAX)) as u32
}
fn ms(n: u32) -> Duration {
    Duration::from_millis(n.into())
}

impl Trial {
    fn video_error(&mut self, code: Code) {
        self.status = match code {
            Code::PermissionDenied => self.lang.denied(),
            Code::WindowFailed => self.lang.window_failed(),
            Code::DisplayChanged => self.lang.display_changed(),
            Code::Cancelled => self.lang.cancelled(),
            Code::StorageFailed => self.lang.video_storage(),
            Code::VideoEncoder => self.lang.video_encoder(),
            Code::VideoAudio => self.lang.video_audio_error(),
            Code::AreaUnavailable => self.lang.unavailable(),
            Code::InvalidSelection => self.lang.video_range(),
            Code::FileUnavailable => self.lang.video_missing(),
            _ => self.lang.capture_failed(),
        };
    }
    pub(super) fn video_key(&mut self, pause: bool) -> Task<Message> {
        if let Some(which) = self.recording {
            let key = if pause {
                self.prefs.pause_key
            } else {
                self.prefs.video_key
            };
            if key != Shortcut::NONE {
                self.change_key(which, key);
            }
            return Task::none();
        }
        if self.video.session.is_some() {
            return self.video_intent(if pause { Intent::Pause } else { Intent::Stop });
        }
        if pause {
            return Task::none();
        }
        self.video_intent(Intent::Open)
    }
    pub(super) fn video_close(&mut self, quit: bool) -> Task<Message> {
        if let Some(session) = &self.video.session {
            if session.stage() == Stage::Ready {
                session.stop();
            } else if matches!(session.stage(), Stage::Live | Stage::Paused) {
                self.video.confirm = true;
                self.video.quit = quit;
                #[cfg(unix)]
                return self.video_reveal();
            }
        }
        Task::none()
    }
    #[cfg(unix)]
    pub(super) fn video_reveal(&mut self) -> Task<Message> {
        let Some(s) = &self.video.session else {
            return Task::none();
        };
        if s.stage() == Stage::Live {
            s.change(Stage::Paused);
        }
        if !matches!(s.stage(), Stage::Ready | Stage::Paused) {
            return Task::none();
        }
        let id = self.card.key.id;
        window::set_mode(id, window::Mode::Windowed).chain(window::gain_focus(id))
    }
    pub(super) fn video_intent(&mut self, intent: Intent) -> Task<Message> {
        use Intent::*;
        if self.fixtures
            || self.card.active.is_some()
            || self.mcp.is_some()
            || self.video.editing
            || self.popup.is_some()
        {
            return Task::none();
        }
        if let Some(s) = self.video.session.clone() {
            match intent {
                Start if s.stage() == Stage::Ready && !self.video.preparing => return self.video_run(s.id),
                Pause if !self.video.confirm => match s.stage() {
                    Stage::Live => {
                        s.change(Stage::Paused);
                        #[cfg(unix)]
                        return self.video_reveal();
                    }
                    Stage::Paused if !self.video.preparing => return self.video_run(s.id),
                    _ => {}
                },
                Cancel if s.stage() == Stage::Ready => s.stop(),
                Stop if matches!(s.stage(), Stage::Live | Stage::Paused) => s.stop(),
                Continue => {
                    self.video.confirm = false;
                    self.video.quit = false;
                }
                _ => {}
            }
            return Task::none();
        }
        if self.work.is_some()
            || self.book.idle().is_err()
            || self.binding.is_some()
            || self.recording.is_some()
            || self.page == Page::Editor
            || matches!(self.card.phase, Phase::Opening | Phase::Closing | Phase::Waiting)
        {
            return Task::none();
        }
        if !matches!(intent, Open) || self.page != Page::Video {
            self.status = "";
        }
        if matches!(intent, Open) {
            self.video.setup = true;
            self.video.confirm = false;
            return self.show(Page::Video);
        }
        if self.page != Page::Video {
            return Task::none();
        }
        match intent {
            Pick(target) => {
                if !video::available() {
                    self.video_error(Code::VideoEncoder);
                    return Task::none();
                }
                #[cfg(windows)]
                if (self.video.mic && self.video.devices[0].is_empty())
                    || (self.video.system && self.video.devices[1].is_empty())
                {
                    self.status = self.lang.video_audio_error();
                    return Task::none();
                }
                let task = self.start_capture(false, target);
                if let Some((id, work::Kind::Capture)) = self.work {
                    let options = Options {
                        format: self.prefs.video_format,
                        mode: self.prefs.video_mode,
                        encoder: Default::default(),
                        #[cfg(windows)]
                        endpoints: std::array::from_fn(|i| {
                            self.video.devices[i].first().map(|(id, _)| id.clone())
                        }),
                        rate: self.prefs.video_fps,
                        quality: self.prefs.video_quality,
                        #[cfg(target_os = "linux")]
                        crop: self.video.crop,
                        clicks: self.video.clicks,
                        cursor: self.video.cursor,
                        navigation: self.video.navigation,
                        style: self.prefs.video_style,
                        microphone: self.video.mic,
                        system: self.video.system,
                    };
                    self.video.session = Some(Session::new(id, options));
                    self.video.confirm = false;
                    self.video.quit = false;
                }
                return task;
            }
            Rate(_) | Quality(_) | Style(_) | Output(_) | Encoding(_) => {
                let mut prefs = self.prefs;
                match intent {
                    Output(format) => {
                        prefs.video_format = format;
                        if format == video::Format::WebM && prefs.video_mode == video::Mode::Hardware {
                            prefs.video_mode = video::Mode::Software
                        }
                    }
                    Encoding(mode) => prefs.video_mode = mode,
                    Rate(rate) => prefs.video_fps = rate,
                    Quality(rate) => prefs.video_quality = rate,
                    Style(style) => prefs.video_style = style,
                    _ => unreachable!(),
                }
                if prefs.save(self.settings_file.as_deref()).is_ok() {
                    self.prefs = prefs;
                } else {
                    self.status = self.lang.video_storage();
                }
            }
            #[cfg(target_os = "linux")]
            Crop(crop) => self.video.crop = crop,
            Clicks => self.video.clicks = !self.video.clicks,
            Cursor => self.video.cursor = !self.video.cursor,
            Navigation => self.video.navigation = !self.video.navigation,
            Effects => self.video.effects = !self.video.effects,
            Mic | System => {
                let system = matches!(intent, System);
                let toggle = if system {
                    &mut self.video.system
                } else {
                    &mut self.video.mic
                };
                *toggle = !*toggle;
                #[cfg(windows)]
                {
                    let index = system as usize;
                    self.video.devices[index].clear();
                    self.video.refresh_devices[index] += 1;
                    let ticket = self.video.refresh_devices[index];
                    if *toggle {
                        return work::background(
                            move || video::devices(system),
                            move |r| Message::Video(Event::Devices(index, ticket, r)),
                        );
                    }
                }
            }
            #[cfg(windows)]
            Device(index) => {
                if let Some(list) = self.video.devices.get_mut(index).filter(|v| !v.is_empty()) {
                    list.rotate_left(1);
                }
            }
            Recent => {
                self.video.reset_options();
                self.video.setup = false;
                return self.show(Page::Video);
            }
            New => {
                self.video.setup = true;
                return self.show(Page::Video);
            }
            Folder => {
                if exports::folder(self.settings_file.as_deref())
                    .and_then(|p| crate::platform::local_tools::open_folder(&p))
                    .is_err()
                {
                    self.status = self.lang.storage_failed();
                }
            }
            Original => {
                if let Some(original) = self.video.original.clone() {
                    self.video.install(original);
                }
            }
            _ => {
                let Some(movie) = self.video.movie.clone() else {
                    return Task::none();
                };
                let length = millis(movie.duration);
                match intent {
                    Play => {
                        if let Err(code) = video::play(&movie) {
                            self.video_error(code);
                        }
                    }
                    From(n) if n < self.video.end => self.video.start = n,
                    To(n) if n > self.video.start && n <= length => self.video.end = n,
                    Seek(n) => self.video.seek = n.min(length.saturating_sub(1)),
                    Refresh if !self.video.preparing => {
                        let n = self.video.seek;
                        self.video.request += 1;
                        let id = self.video.request;
                        self.video.preparing = true;
                        return work::background(
                            move || video::preview(&movie, ms(n)).map(Arc::from),
                            move |r| Message::Video(Event::Still(id, r)),
                        );
                    }
                    Trim(format) if movie.format != video::Format::Gif => {
                        let gif = format == video::Format::Gif;
                        let start = ms(self.video.start);
                        let end = if self.video.end == length {
                            movie.duration
                        } else {
                            ms(self.video.end)
                        };
                        if start >= end || gif && end - start > Duration::from_secs(30) {
                            self.status = self.lang.video_range();
                            return Task::none();
                        }
                        self.video.editing = true;
                        self.video.request += 1;
                        let id = self.video.request;
                        let q = self.prefs.video_quality;
                        return work::background(
                            move || video::edit(&movie, start, end, format, q),
                            move |r| Message::Video(Event::Edited(id, r)),
                        );
                    }
                    _ => {}
                }
            }
        }
        Task::none()
    }
    fn video_run(&mut self, id: u64) -> Task<Message> {
        self.video.preparing = true;
        #[cfg(windows)]
        return window::run(self.card.key.id, |w| native::selection::exclude(w, true))
            .map(move |ok| Message::Video(Event::Protected(id, ok)));
        #[cfg(unix)]
        return window::set_mode(self.card.key.id, window::Mode::Hidden).chain(Task::perform(
            async {
                tokio::time::sleep(Duration::from_millis(250)).await;
            },
            move |()| Message::Video(Event::Protected(id, true)),
        ));
    }
    pub(super) fn video_select(&self) -> Task<Message> {
        let session = self.video.session.clone().unwrap();
        let id = session.id;
        let lang = self.lang;
        let target = self.capture_target;
        let settings = self.settings_file.clone();
        work::background(
            move || {
                let dir = exports::folder(settings.as_deref())?;
                session.prepare(&dir)?;
                native::video(lang, target, &session, &dir)
            },
            move |r| Message::Video(Event::Done(id, r)),
        )
    }
    pub(super) fn video_tick(&mut self) -> Option<Task<Message>> {
        let session = self.video.session.as_ref()?;
        if session.stage() == Stage::Ready && self.work == Some((session.id, work::Kind::Capture)) {
            self.book.abort(session.id);
            self.work = None;
            self.video.preparing = false;
            self.status = "";
            return Some(self.show(Page::Video));
        }
        None
    }
    pub(super) fn video_event(&mut self, event: Event) -> Task<Message> {
        match event {
            #[cfg(windows)]
            Event::Devices(index, ticket, result)
                if self.video.refresh_devices.get(index) == Some(&ticket) =>
            {
                match result {
                    Ok(list) => self.video.devices[index] = list,
                    Err(code) => {
                        if index == 0 {
                            self.video.mic = false;
                        } else {
                            self.video.system = false;
                        }
                        self.video_error(code);
                    }
                }
            }
            Event::Protected(id, ok) => {
                let Some(s) = self.video.session.as_ref().filter(|s| s.id == id) else {
                    return Task::none();
                };
                self.video.preparing = false;
                if ok {
                    s.change(Stage::Live);
                } else {
                    self.status = self.lang.unavailable();
                }
            }
            Event::Done(id, result) if self.video.session.as_ref().is_some_and(|s| s.id == id) => {
                if self.work == Some((id, work::Kind::Capture)) {
                    self.book.abort(id);
                    self.work = None;
                }
                self.video.session = None;
                self.video.preparing = false;
                self.video.reset_options();
                self.video.confirm = false;
                let quit = std::mem::take(&mut self.video.quit);
                match result {
                    Ok(movie) => {
                        self.video.original = Some(movie.clone());
                        self.video.install(movie);
                        self.status = self.lang.video_saved();
                        if quit {
                            return self.control(Control::Quit);
                        }
                    }
                    Err(code) => self.video_error(code),
                }
                let visible = self.card.phase == Phase::Ready;
                let open = self.show(Page::Video);
                if visible {
                    #[cfg(windows)]
                    return window::run(self.card.key.id, |w| native::selection::exclude(w, false))
                        .discard()
                        .chain(open);
                    #[cfg(unix)]
                    return window::set_mode(self.card.key.id, window::Mode::Windowed).chain(open);
                }
                return open;
            }
            Event::Edited(id, result) if self.video.request == id => {
                self.video.editing = false;
                self.video.preparing = false;
                match result {
                    Ok(movie) => {
                        self.video.install(movie);
                        self.status = self.lang.video_saved();
                    }
                    Err(code) => self.video_error(code),
                }
            }
            Event::Still(id, result) if self.video.request == id => {
                self.video.preparing = false;
                match result {
                    Ok(bytes) => self.video.still = still(&bytes).ok(),
                    Err(code) => self.video_error(code),
                }
            }
            _ => {}
        }
        Task::none()
    }
    pub(super) fn video_drag(&mut self) -> Result<Task<Message>, Code> {
        if self.page != Page::Video || self.video.busy() || self.video.setup {
            return Err(Code::InvalidSelection);
        }
        let movie = self.video.movie.clone().ok_or(Code::FileUnavailable)?;
        movie.verify()?;
        self.card.active = Some(0);
        Ok(native::start(self.card.key.id, core::Delivery::Video(movie)).map(|r| Message::Finished(0, r)))
    }
}
