#[cfg(target_os = "linux")]
mod accessibility;
mod ai;
mod card;
mod editor;
mod shortcuts;
mod support;
use crate::{
    i18n::Language,
    preferences::{Binding, Locale, Preferences, Shortcut},
};
#[cfg(windows)]
mod integration;
#[cfg(test)]
mod tests;
mod tray;
mod tools;
mod updates;
mod work;
mod video;

use crate::{
    app::core::{self, Library, Transfer},
    domain::{
        launch::{Action, Launch},
        Capture, Code, DragTarget as Target, Job, Outcome, LIMIT,
    },
    platform::native::{self, Signal},
    storage::{cleanup, Store},
};
use iced::{event, keyboard, mouse, window, Event, Point, Size, Subscription, Task};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Card,
    #[cfg(test)]
    Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Key {
    id: window::Id,
    generation: u64,
    role: Role,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Dormant,
    Opening,
    Ready,
    Waiting,
    Closing,
}

struct CardWindow {
    key: Key,
    phase: Phase,
    cursor: Option<Point>,
    gesture: Option<(Point, Target)>,
    active: Option<u64>,
}

impl CardWindow {
    fn new(id: window::Id) -> Self {
        static GENERATION: AtomicU64 = AtomicU64::new(1);
        Self {
            key: Key { id, generation: GENERATION.fetch_add(1, Ordering::Relaxed), role: Role::Card },
            phase: Phase::Opening,
            cursor: None,
            gesture: None,
            active: None,
        }
    }

    fn press(&mut self, key: Key, target: Target) {
        if self.key == key && self.phase == Phase::Ready && self.active.is_none() && self.gesture.is_none() {
            self.gesture = self.cursor.map(|point| (point, target));
        }
    }

    fn moved(&mut self, point: Point) -> Option<Target> {
        self.cursor = Some(point);
        let (start, target) = self.gesture?;
        if start.distance(point) < 5.0 {
            return None;
        }
        self.gesture = None;
        Some(target)
    }

    fn request_close(&mut self) -> bool {
        self.gesture = None;
        if self.phase == Phase::Closing {
            return false;
        }
        if self.active.is_some() {
            self.phase = Phase::Waiting;
            return false;
        }
        self.phase = Phase::Closing;
        true
    }

    fn complete(&mut self, attempt: u64) -> bool {
        if self.active != Some(attempt) {
            return false;
        }
        self.active = None;
        self.phase == Phase::Waiting && self.request_close()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Support(support::Section),
    Video,
    Ai,
    AiRequest,
    Tools,
    #[cfg(unix)]
    Pick(bool),
    History,
    Settings,
    #[cfg(windows)]
    Integration,
    Folded,
    Editor,
    Reveal,
    Forget,
    Clear,
}

#[derive(Clone)]
enum Control {
    Help(support::Intent),
    Video(video::Intent),
    Ai(ai::Intent),
    Menu(bool),
    Tool(tools::Action),
    Capture(bool),
    #[cfg(unix)]
    Pick(native::CaptureTarget),
    Edit(editor::Command),
    ConfirmReveal,
    Select(String),
    Page(Page),
    Copy(usize),
    Remove(usize),
    Forget,
    Clear,
    Language(Locale),
    Record(Binding),
    ResetKey(Binding),
    Update(updates::Intent),
    #[cfg(windows)]
    Windows(integration::Intent),
    Quit,
}

struct Startup {
    base: PathBuf,
    prefs: Preferences,
    settings_file: Option<PathBuf>,
    fixtures: bool,
    first: Launch,
    desktop: Option<native::desktop::Desktop>,
    events: Option<iced::futures::channel::mpsc::UnboundedReceiver<Signal>>,
}

struct Trial {
    #[cfg(target_os = "linux")]
    reader: Option<accessibility::Bridge>,
    help:support::State,
    video:video::State,
    mcp: Option<ai::Pending>,
    mcp_failed: bool,
    tools: tools::State,
    root: PathBuf,
    book: Library,
    card: CardWindow,
    job: Option<Job>,
    jobs: Vec<Job>,
    thumbnails: Vec<iced::widget::image::Handle>,
    held: Vec<cleanup::Retained>,
    status: &'static str,
    fixtures: bool,
    page: Page,
    menu_open: bool,
    editor: Option<editor::Editor>,
    seq: u64,
    pointer: bool,
    last_input: Instant,
    deferred: Option<Action>,
    capture_after_close: Option<u64>,
    capture_target: native::CaptureTarget,
    work: Option<(u64, work::Kind)>,
    tray: bool,
    popup: Option<tray::Popup>,
    pending_tray: Option<(i32, i32)>,
    #[cfg(unix)]
    pending_settings: bool,
    keys: [bool; 4],
    prefs: Preferences,
    settings_file: Option<PathBuf>,
    lang: Language,
    recording: Option<Binding>,
    binding: Option<(Binding, Shortcut)>,
    notice: &'static str,
    updater: updates::Updater,
    #[cfg(windows)]
    windows: integration::Integration,
    desktop: Option<native::desktop::Desktop>,
}

#[derive(Clone)]
enum Message {
    #[cfg(target_os = "linux")]
    Reader(accessibility::Request),
    #[cfg(target_os = "linux")]
    ReaderFocused(window::Id),
    Help(support::Event),
    Video(video::Event),
    AiRequest(Result<crate::mcp::Request, ()>),
    AiClip(u64,Result<Arc<crate::storage::video::Review>,Code>),
    AiPreview(u64, Result<Arc<ai::Preview>, Code>),
    PinDrag(window::Id),
    Text(u64, Result<String, Code>),
    SavedCapture(u64, work::ResultData, bool),
    Recorded(u64, Result<Option<Arc<image::RgbaImage>>, Code>),
    Ready(window::Id),
    MoveCard(Key),
    Press(Key, u64, Target),
    Move(window::Id, Point),
    Reset(window::Id),
    Leave(window::Id),
    Key(window::Id, keyboard::Key, keyboard::Modifiers),
    Blur(window::Id),
    Control(Key, u64, Control),
    TrayAction(window::Id, tray::Item),
    Signal(Signal),
    Close(window::Id),
    Closed(window::Id),
    Finished(u64, Outcome),
    Selected(u64, Result<Arc<image::RgbaImage>, Code>),
    Completed(u64, work::ResultData),
    Update(updates::Event),
    #[cfg(windows)]
    Windows(integration::Event),
    Tick,
    #[cfg(debug_assertions)]
    FixtureFrame(bool),
    #[cfg(target_os = "linux")]
    DragTick,
}

// 작업 메시지에는 사진이 있을 수 있어 디버그 출력도 제한한다.
impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SnapperDrop")
    }
}

pub fn run() -> Result<(), Code> {
    #[cfg(debug_assertions)]
    let fixtures = crate::fixture_count().is_some();
    #[cfg(not(debug_assertions))]
    let fixtures = false;
    let first = if fixtures {
        Launch::User(Action::Recent)
    } else {
        native::launch_request().ok_or(Code::InvalidSelection)?
    };
    let settings_file = Preferences::path();
    let prefs = Preferences::load(settings_file.as_deref());
    let (desktop, events) = if fixtures {
        (None, None)
    } else {
        let Some((owner, stream)) = native::desktop::connect(first, prefs)? else { return Ok(()) };
        (Some(owner), Some(stream))
    };
    #[cfg(windows)]
    let _runtime = if fixtures { None } else { Some(native::selection::Runtime::start()?) };
    let boot = std::sync::Mutex::new(Some(Startup {
        base: native::base()?,
        prefs,
        settings_file,
        fixtures,
        first,
        events,
        desktop,
    }));
    iced::daemon(
        move || Trial::boot(boot.lock().unwrap().take().expect("한 번만 시작합니다")),
        Trial::update,
        card::view,
    )
    .title(|state:&Trial,id:window::Id| {
        if id==state.card.key.id{
            if let Some(title)=state.focus_label(){return format!("SnapperDrop · {title}")}
        }
        String::from("SnapperDrop")
    })
    .default_font(native::FONT)
    .style(|_, theme| card::surface(theme))
    .subscription(Trial::subscription)
    .run()
    .map_err(|_| Code::WindowFailed)
}

impl Trial {
    fn boot(start: Startup) -> (Self, Task<Message>) {
        let root = start.base.join(if start.fixtures { "fixtures-v1" } else { "transfers-v1" });
        Self::prepare(start, root)
    }

    fn prepare(start: Startup, root: PathBuf) -> (Self, Task<Message>) {
        let lang = start.prefs.locale.language();
        let (book, status) = match core::library(&root) {
            Ok(book) => (book, ""),
            Err(_) => (Library::new(), lang.load_failed()),
        };
        let mut card = CardWindow::new(window::Id::unique());
        card.phase = Phase::Dormant;
        let (tray, keys) = start.desktop.as_ref().map(|d| (d.tray, d.keys)).unwrap_or_default();

        let mut state = Self {
            #[cfg(target_os = "linux")]
            reader: None,
            help:Default::default(),
            video:video::State::default(),
            mcp: None,
            mcp_failed: false,
            tools: tools::State::default(),
            root,
            book,
            card,
            job: None,
            jobs: vec![],
            thumbnails: vec![],
            status,
            held: vec![],
            page: Page::Main,
            menu_open: false,
            editor: None,
            seq: 0,
            pointer: false,
            last_input: Instant::now(),
            deferred: None,
            work: None,
            capture_after_close: None,
            capture_target: native::CaptureTarget::Area,
            tray,
            popup: None,
            pending_tray: None,
            #[cfg(unix)]
            pending_settings: false,
            keys,
            prefs: start.prefs,
            settings_file: start.settings_file,
            lang,
            recording: None,
            binding: None,
            notice: "",
            updater: updates::Updater::new(),
            #[cfg(windows)]
            windows: integration::Integration::new(start.prefs, start.desktop.as_ref().and_then(|d| d.print)),
            fixtures: start.fixtures,
            desktop: start.desktop,
        };
        let events = start.events.map(|s| Task::run(s, Message::Signal)).unwrap_or_default();
        let task = match start.first {
            Launch::User(Action::Capture) => state.capture(false),
            Launch::User(Action::Recent) => {let page=state.start_page();state.show(page)},
            #[cfg(windows)]
            Launch::SignIn if state.prefs.start_in_tray => {
                state.windows.recover_at =
                    (!state.reachable()).then(|| Instant::now() + Duration::from_secs(10));
                Task::none()
            }
            #[cfg(windows)]
            Launch::SignIn => state.show(Page::Main),
        };
        let task =
            if state.desktop.is_some() { Task::batch([task, state.check_updates(false)]) } else { task };
        (state, Task::batch([task, events]))
    }

    fn subscription(&self) -> Subscription<Message> {
        let input = event::listen_with(|event, status, id| match event {
            Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::Move(id, position)),
            Event::Mouse(mouse::Event::CursorLeft) => Some(Message::Leave(id)),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Mouse(mouse::Event::WheelScrolled { .. }) => Some(Message::Reset(id)),
            #[cfg(target_os = "linux")]
            Event::Window(window::Event::Focused) => Some(Message::ReaderFocused(id)),
            Event::Window(window::Event::Unfocused) => Some(Message::Blur(id)),
            #[cfg(windows)]
            Event::Window(window::Event::Focused) => Some(Message::Windows(integration::Event::Focus(id))),
            Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. })
                if status == event::Status::Ignored =>
            {
                Some(Message::Key(id, key, modifiers))
            }
            Event::Window(window::Event::CloseRequested) => Some(Message::Close(id)),
            Event::Window(window::Event::Closed) => Some(Message::Closed(id)),
            _ => None,
        });
        let input = if self.desktop.is_some() && self.updater.portable && self.prefs.auto_update_check {
            Subscription::batch([
                input,
                iced::time::every(Duration::from_secs(3600)).map(|_| Message::Update(updates::Event::Timer)),
            ])
        } else {
            input
        };
        #[cfg(windows)]
        let recovering = self.windows.recover_at.is_some();
        #[cfg(not(windows))]
        let recovering = false;
        #[cfg(target_os = "linux")]
        let input = if self.card.active.is_some() && native::wayland() {
            Subscription::batch([
                input,
                iced::time::every(Duration::from_millis(16)).map(|_| Message::DragTick),
            ])
        } else {
            input
        };
        let input = if self.desktop.is_some() && self.prefs.mcp_enabled && !self.mcp_failed {
            Subscription::batch([input, Subscription::run(crate::mcp::listen).map(Message::AiRequest)])
        } else { input };
        if self.video.session.is_some(){
            return Subscription::batch([input,iced::time::every(Duration::from_millis(150)).map(|_|Message::Tick)]);
        }
        if !recovering && self.mcp.is_none() && self.jobs.is_empty() && self.held.is_empty() {
            input
        } else {
            Subscription::batch([input, iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick)])
        }
    }

    fn refresh(&mut self) {
        let now = Instant::now();
        self.book.expire(now);
        let snapshot = self.book.snapshot(now);
        self.seq = snapshot.seq;
        self.jobs = snapshot.jobs;
        let job = self.jobs.iter().find(|j| Some(&j.id) == snapshot.active_job_id.as_ref()).cloned();
        // Iced caches decoded images and texture uploads by handle. Paging or folding
        // does not change the immutable PNGs belonging to this revision.
        let unchanged = self.job.as_ref().zip(job.as_ref()).is_some_and(|(old, new)| {
            old.id == new.id && old.revision == new.revision && old.photos == new.photos
                && self.thumbnails.len() == new.photos.len()
        });
        self.job = job;
        if unchanged {
            self.retire(now);
            return;
        }
        self.thumbnails.clear();
        if let Some(job) = &self.job {
            for photo in &job.photos {
                if let Ok(bytes) =
                    self.book.thumbnail(&job.id, &photo.id, now).and_then(|(files, i)| files.thumbnail(i))
                {
                    self.thumbnails.push(iced::widget::image::Handle::from_bytes(bytes));
                }
            }
            if self.thumbnails.len() != job.photos.len() {
                self.job = None;
                self.thumbnails.clear();
                self.status = self.lang.preview_failed();
            }
        }
        self.retire(now);
    }

    fn retire(&mut self, now: Instant) {
        for (files, holds) in self.book.take_retired(now) {
            if let Some(held) = files.release(&holds, now) {
                self.held.push(held);
            }
        }
        self.held.retain_mut(|hold| hold.pending(now));
    }

    fn show(&mut self, page: Page) -> Task<Message> {
        if page != Page::AiRequest && self.work.is_none() {
            self.dismiss_mcp(crate::mcp::Failure::Cancelled);
        }
        #[cfg(windows)]
        {
            self.windows.recover_at = None;
            if self.page != page {
                self.windows.focus = None;
                if page == Page::Integration {
                    let task = self.display(page);
                    return Task::batch([task, self.query_login(None)]);
                }
            }
        }
        self.display(page)
    }

    fn display(&mut self, page: Page) -> Task<Message> {
        self.help.focus=None;
        if page!=self.page {self.help.leave();}
        if self.page==Page::Video && page!=Page::Video && self.video.session.is_none(){
            self.video.reset_options();
        }
        if self.card.phase == Phase::Closing {
            self.deferred = Some(Action::Recent);
            return Task::none();
        }
        self.last_input = Instant::now();
        self.card.gesture = None;
        self.refresh();
        if self.page != page {
            self.recording = None;
            self.notice = "";
        }
        self.page = page;
        self.menu_open = false;
        if page != Page::Editor {
            self.editor = None;
        }
        if page == Page::Editor && !self.editor.as_ref().is_some_and(|e| e.matches(self.job.as_ref())) {
            self.editor = None;
            self.page = Page::Main;
        }
        let settings = card::layout(self);
        if self.card.phase == Phase::Dormant {
            let (id, open) = window::open(settings);
            self.card = CardWindow::new(id);
            self.pointer = false;
            #[cfg(unix)]
            if let Some(owner) = &self.desktop {
                return open.discard().chain(owner.service.attach(id, self.lang)).map(Message::Ready);
            }
            #[cfg(target_os = "linux")]
            if self.fixtures {
                return open.then(native::attach_card).map(Message::Ready);
            }
            return open.map(Message::Ready);
        }
        let id = self.card.key.id;
        let size = settings.size;
        #[cfg(windows)]
        return window::run(id, move |window| native::position_card(window, size)).then(move |placed| {
            if placed {
                Task::none()
            } else {
                window::resize(id, size)
            }
        });
        #[cfg(not(windows))]
        let reposition = window::monitor_size(id).then(move |resolution| {
            if let Some(screen) = resolution {
                window::move_to(id, card::anchor(size, screen))
            } else {
                Task::none()
            }
        });
        #[cfg(not(windows))]
        window::resize(id, size).chain(reposition)
    }

    fn reachable(&self) -> bool {
        // The Unix instance listener also accepts --recent from the app launcher.
        self.tray || self.keys[1] || cfg!(unix) && self.desktop.is_some()
    }

    fn invoke(&mut self, action: Action) -> Task<Message> {
        if self.video.busy()||self.card.active.is_some(){return Task::none();}
        if self.fixtures || self.book.idle().is_err() {
            return Task::none();
        }
        // An explicit tray action supersedes a review. It must never inherit its capture mode.
        self.dismiss_mcp(crate::mcp::Failure::Cancelled);
        match self.card.phase {
            Phase::Opening | Phase::Closing => {
                if action == Action::Capture || (self.deferred.is_none() && self.pending_tray.is_none()) {
                    self.deferred = Some(action);
                }
                return Task::none();
            }
            Phase::Waiting => return Task::none(),
            _ => {}
        }
        match action {
            Action::Capture => self.capture(false),
            Action::Recent => {
                let _ = self.book.show_recent(None, Instant::now());
                self.status =
                    if self.book.snapshot(Instant::now()).jobs.is_empty() { self.lang.empty() } else { "" };
                let show = self.show(Page::Main);
                show.chain(window::gain_focus(self.card.key.id))
            }
        }
    }

    fn control(&mut self, intent: Control) -> Task<Message> {
        if self.card.active.is_some() && self.page==Page::Video{return Task::none();}
        if let Control::Video(action)=intent{return self.video_intent(action);}
        if self.video.busy(){
            if matches!(intent,Control::Quit|Control::Page(Page::Main)){return self.video_close(matches!(intent,Control::Quit));}
            return Task::none();
        }
        if self.book.idle().is_err() {
            return Task::none();
        }
        self.menu_open = false;
        match intent {
            Control::Help(action) =>return self.help_intent(action),
            Control::Ai(action) => return self.mcp_intent(action),
            Control::Tool(action) if self.page == Page::Tools && !self.fixtures => return self.tool(action),
            Control::Menu(open) if self.page == Page::Main && !self.fixtures => {
                self.card.gesture = None;
                self.menu_open = open;
            }
            Control::Quit if self.book.begin_quit().is_ok() => {
                #[cfg(target_os = "linux")]
                native::wayland::detach();
                return iced::exit();
            }
            Control::Update(intent) => return self.update_intent(intent),
            #[cfg(windows)]
            Control::Windows(intent) => return self.windows_intent(intent),
            Control::Language(locale) if self.page == Page::Settings => {
                self.recording = None;
                self.prefs.locale = locale;
                self.lang = locale.language();
                self.status = "";
                self.save_preferences();
                #[cfg(unix)]
                if let Some(owner) = &self.desktop {
                    return owner.service.attach(self.card.key.id, self.lang).discard();
                }
            }
            Control::Record(which) if self.page == Page::Settings && self.binding.is_none() => {
                #[cfg(target_os = "linux")]
                if which.index().is_some()
                    && self.desktop.as_ref().is_some_and(|d| d.service.system_shortcuts())
                {
                    self.notice = self.lang.portal_keys();
                    if let Some(d) = &self.desktop {
                        d.service.configure();
                    }
                    return Task::none();
                }
                self.recording = Some(which);
                self.notice = self.lang.record_help();
            }
            Control::ResetKey(which) if self.page == Page::Settings && self.binding.is_none() => {
                self.change_key(which, Preferences::default().get(which));
            }
            Control::Clear if self.page == Page::Clear && self.book.clear_history().is_ok() => {
                self.status = self.lang.cleared();
                return self.show(Page::Main);
            }
            Control::Capture(append) if self.page == Page::Main => {
                #[cfg(windows)]
                return self.capture(append);
                #[cfg(unix)]
                return self.show(Page::Pick(append));
            }
            #[cfg(unix)]
            Control::Pick(target) => {
                if let Page::Pick(append) = self.page {
                    return self.start_capture(append, target);
                }
            }
            Control::Edit(command) => return self.edit(command),
            Control::ConfirmReveal if self.page == Page::Reveal => {
                if let Some(job) = &self.job {
                    self.status = match self.book.restore_source(&job.id, job.revision, Instant::now()) {
                        Ok(_) => self.lang.restored(),
                        Err(_) => self.lang.restore_failed(),
                    };
                }
                return self.show(Page::Main);
            }
            Control::Page(page) => {
                if page == Page::Main && self.page != Page::Folded {
                    self.status = "";
                }
                return self.show(page);
            }
            Control::Select(id) => {
                if self.book.show_recent(Some(&id), Instant::now()).is_ok() {
                    self.status = "";
                } else {
                    self.status = self.lang.selected_expired();
                }
                return self.show(Page::Main);
            }
            Control::Copy(index) if self.page == Page::Main => return self.file_action(index, false),
            Control::Remove(index) if self.page == Page::Main => return self.file_action(index, true),
            Control::Forget if self.page == Page::Forget => {
                if let Some(job) = &self.job {
                    if self.book.forget(&job.id, job.revision, Instant::now()).is_ok() {
                        self.status = self.lang.forgot();
                    }
                }
                return self.show(Page::Main);
            }
            _ => {}
        }
        Task::none()
    }

    fn handle_signal(&mut self, signal: Signal) -> Task<Message> {
        if let Signal::Video(pause)=signal{return self.video_key(pause);}
        if self.page==Page::Video&&self.card.active.is_some(){return Task::none();}
        if self.video.busy(){
            return match signal{
                #[cfg(unix)]
                Signal::Quit=>self.video_close(true),
                #[cfg(unix)]
                Signal::Invoke(Action::Recent)|Signal::Hotkey(Action::Recent)|Signal::Settings=>self.video_reveal(),
                #[cfg(windows)]
                Signal::Tray{..}=>window::gain_focus(self.card.key.id),
                _=>Task::none(),
            };
        }

        if self.mcp.is_some() && matches!(signal, Signal::Invoke(_) | Signal::Hotkey(_)) {
            return Task::none();
        }
        match signal {
            #[cfg(windows)]
            Signal::PrintScreen(id) => return self.print_pressed(id),
            #[cfg(windows)]
            Signal::PrintResult(result) => self.finish_print(result),
            Signal::Hotkey(action) if self.recording.is_some() => {
                if let Some(which) = self.recording {
                    let key = if action == Action::Capture { self.prefs.capture } else { self.prefs.recent };
                    self.change_key(which, key);
                }
            }
            Signal::Hotkey(action) | Signal::Invoke(action) => {
                if let Some(menu) = &mut self.popup {
                    return menu.dismiss(Some(match action {
                        Action::Capture => tray::Item::Capture,
                        Action::Recent => tray::Item::Recent,
                    }));
                }
                return self.invoke(action);
            }
            #[cfg(unix)]
            Signal::Settings => {
                if self.card.active.is_none() {
                    if self.work.is_some() || matches!(self.card.phase, Phase::Opening | Phase::Closing) {
                        self.pending_settings = true;
                    } else {
                        return self.show(Page::Settings).chain(window::gain_focus(self.card.key.id));
                    }
                }
            }
            #[cfg(unix)]
            Signal::Quit => return self.control(Control::Quit),
            #[cfg(target_os = "linux")]
            Signal::TrayUnavailable => self.tray = false,
            #[cfg(target_os = "linux")]
            Signal::PortalKeys(keys) => self.keys = keys,
            Signal::Video(_) => unreachable!(),
            Signal::TrayReady => {
                self.tray = true;
                #[cfg(windows)]
                {
                    self.windows.recover_at = None;
                }
            }
            #[cfg(any(windows, test))]
            Signal::Tray { x, y } => return self.toggle_tray(x, y),
            Signal::Rebound(ok) => self.finish_binding(ok),
            Signal::Disconnected => {
                #[cfg(windows)]
                {
                    self.windows.disconnect();
                }
                self.tray = false;
                self.pending_tray = None;
                self.keys = [false; 4];
                self.binding = None;
                self.recording = None;
                self.status = self.lang.tray_failed();
                if let Some(menu) = &mut self.popup {
                    return menu.dismiss(Some(tray::Item::Settings));
                }
                if self.work.is_none() && self.card.active.is_none() {
                    return self.show(Page::Settings);
                }
            }
        }
        Task::none()
    }

    fn start(&mut self, target: Target) -> Result<Task<Message>, Code> {
        if target==Target::Video {return self.video_drag();}
        let job = self.job.as_ref().ok_or(Code::StaleJob)?;
        let selection = target.selection(job)?;
        let transfer = Transfer::reserve(&mut self.book, selection, Instant::now())?;
        let id = transfer.id;
        if !self.book.activate_drag(id) {
            self.book.finish_drag(id, Outcome::Failed, Instant::now());
            return Err(Code::DragFailed);
        }
        self.card.active = Some(id);
        self.status = self.lang.drag_hint();
        Ok(native::start(self.card.key.id, core::Delivery::Photos(transfer)).map(move |result| Message::Finished(id, result)))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        #[cfg(target_os = "linux")]
        {
            let focused = match &message {
                Message::Blur(id) if *id == self.card.key.id => Some(false),
                Message::ReaderFocused(id) if *id == self.card.key.id => Some(true),
                Message::Move(..) | Message::Leave(_) | Message::Reset(_) | Message::DragTick => {
                    return self.update_card(message);
                }
                _ => None,
            };
            let task = match message {
                Message::Reader(request) => self.reader_action(request),
                Message::ReaderFocused(_) => Task::none(),
                _ => self.update_card(message),
            };
            Task::batch([task, self.sync_reader(focused)])
        }
        #[cfg(not(target_os = "linux"))]
        self.update_card(message)
    }

    fn update_card(&mut self, message: Message) -> Task<Message> {
        if matches!(&message,Message::Control(..)|Message::Blur(_)|Message::Video(_)|Message::AiClip(..)|Message::AiPreview(..)){self.help.focus=None}
        self.help.observe(&message);
        let message = match message {
            Message::Help(event)=>return self.help_event(event),
            Message::Video(event)=>return self.video_event(event),
            Message::AiRequest(request) => return self.mcp_request(request),
            Message::AiClip(id,result)=>return self.mcp_clip(id,result),
            Message::AiPreview(id, result) => return self.mcp_preview(id, result),
            other => other,
        };
        let task = self.dispatch(message);
        if self.tools.pin.as_ref().is_some_and(|pin| {
            !self.jobs.iter().any(|job| job.id == pin.source && job.revision == pin.revision)
        }) {
            return Task::batch([self.unpin(), task]);
        }
        task
    }

    fn dispatch(&mut self, message: Message) -> Task<Message> {
        let current = self.card.key.id;
        let now = Instant::now();
        if matches!(&message, Message::Closed(id) if self.tools.closing_pin == Some(*id)) {
            self.tools.closing_pin = None;
            if self.card.phase == Phase::Dormant {
                if let Some(ticket) = self.capture_after_close.take() {
                    return self.select(ticket);
                }
            }
            return Task::none();
        }
        if let Some(pin) = &self.tools.pin {
            let id = pin.id;
            match &message {
                Message::PinDrag(w) if *w == id => return window::drag(id),
                Message::Closed(w) if *w == id => {
                    self.tools.pin = None;
                    return Task::none();
                }
                Message::Close(w) | Message::Key(w, keyboard::Key::Named(keyboard::key::Named::Escape), _)
                    if *w == id => return self.unpin(),
                _ => {}
            }
        }
        if let Some(menu) = &mut self.popup {
            match message {
                Message::Ready(id) if id == menu.id => return menu.ready(),
                Message::TrayAction(id, item) if id == menu.id => return menu.dismiss(Some(item)),
                Message::Blur(id) | Message::Close(id) if id == menu.id => return menu.dismiss(None),
                Message::Closed(id) if id == menu.id => return self.tray_closed(),
                Message::Key(id, keyboard::Key::Named(key), _) if id == menu.id => return menu.key(key),
                Message::Move(id, _) if id == menu.id => menu.mouse_moved(),
                // 메뉴를 닫는 클릭 한 번으로 카드의 다른 동작까지 실행하지 않는다.
                Message::Control(..) | Message::Press(..) | Message::MoveCard(_) | Message::Key(..) => {
                    return Task::none();
                }
                _ => {}
            }
        }
        match message {
            #[cfg(target_os = "linux")]
            Message::DragTick => native::wayland::dispatch(),
            #[cfg(windows)]
            Message::Windows(event) => return self.windows_event(event),
            Message::Update(event) => return self.update_event(event),
            Message::Ready(id) if id == current && self.card.phase == Phase::Opening => {
                self.card.phase = Phase::Ready;
                if self.desktop.is_some() {
                    static FIRST: std::sync::Once = std::sync::Once::new();
                    FIRST.call_once(crate::updates::acknowledge);
                }
                #[cfg(unix)]
                if std::mem::take(&mut self.pending_settings) {
                    self.deferred = None;
                    return self.handle_signal(Signal::Settings);
                }
                let tray = self.pending_tray.take();
                if let Some(action) = self.deferred.take() {
                    return self.invoke(action);
                }
                if let Some((x, y)) = tray {
                    return self.toggle_tray(x, y);
                }
            }
            Message::Signal(signal) => return self.handle_signal(signal),
            Message::Control(key, seq, intent)
                if key == self.card.key && self.card.phase == Phase::Ready && self.seq == seq =>
            {
                self.last_input = now;
                return self.control(intent);
            }
            Message::MoveCard(key) if key == self.card.key && self.card.active.is_none() => {
                self.card.gesture = None;
                return window::drag(current);
            }
            Message::Press(key, seq, target)
                if seq == self.seq
                    && ((self.page==Page::Main && target!=Target::Video)||(self.page==Page::Video && target==Target::Video && !self.video.busy()))
                    && !self.menu_open
                    && self.book.idle().is_ok() =>
            {
                self.card.press(key, target)
            }
            Message::Move(id, point) if id == current => {
                #[cfg(target_os = "linux")]
                native::wayland::dispatch();
                self.pointer = true;
                self.last_input = now;
                if let Some(target) = self.card.moved(point) {
                    match self.start(target) {
                        Ok(task) => return task,
                        Err(_) => self.status = self.lang.drag_failed(),
                    }
                }
            }
            Message::Reset(id) if id == current => {
                self.card.gesture = None;
                self.last_input = now;
            }
            Message::Leave(id) if id == current => {
                self.pointer = false;
                self.last_input = now;
            }
            Message::Blur(id) if id == current => {
                #[cfg(windows)]
                {
                    self.windows.focus = None;
                }
                if self.recording.take().is_some() {
                    self.notice = "";
                }
                self.menu_open = false;
                self.card.gesture = None;
                self.pointer = false;
                if let Some(editor) = &mut self.editor {
                    editor.cancel_mark();
                }
            }
            Message::Key(id, key, modifiers) if id == current && self.card.phase == Phase::Ready => {
                self.last_input = now;
                #[cfg(target_os = "linux")]
                if self.card.active.is_some() && key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    native::cancel_drag();
                    return Task::none();
                }
                if self.book.idle().is_err() || self.card.active.is_some() {
                    return Task::none();
                }
                if self.menu_open {
                    if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                        self.menu_open = false;
                    }
                    return Task::none();
                }
                if let Some(which) = self.recording {
                    self.record_key(which, &key, modifiers);
                    return Task::none();
                }
                #[cfg(windows)]
                if let Some(task) = self.integration_key(&key, modifiers) {
                    return task;
                }
                if let Some(task)=self.support_key(&key,modifiers){return task;}
                if self.page==Page::Video && self.video.session.is_some(){
                    use keyboard::key::Named;
                    return match key {
                        keyboard::Key::Named(Named::Escape)=>self.video_close(false),
                        keyboard::Key::Named(Named::Space)=>self.video_key(true),
                        keyboard::Key::Named(Named::Enter)=>self.video_key(false),
                        _=>Task::none(),
                    };
                }
                if self.page == Page::Main
                    && !self.fixtures
                    && shortcuts::pressed(&key, modifiers) == Some(self.prefs.copy)
                {
                    if let Some(i) = self.thumbnails.len().checked_sub(1) {
                        return self.file_action(i, false);
                    }
                    return Task::none();
                }
                if self.page == Page::Editor {
                    if let Some(command) = editor::shortcut(&key, modifiers) {
                        self.help.focus = None;
                        return self.edit(command);
                    }
                } else if !self.fixtures && !modifiers.command() && !modifiers.alt() {
                    match (self.page, key.as_ref()) {
                        (Page::Main, keyboard::Key::Character("e" | "E")) => {
                            return self.edit(editor::Command::Open)
                        }
                        (Page::Main, keyboard::Key::Character("r" | "R")) => return self.show(Page::History),
                        (Page::History, keyboard::Key::Character(number)) => {
                            if let Some(job) = number
                                .parse::<usize>()
                                .ok()
                                .and_then(|n| n.checked_sub(1))
                                .and_then(|i| self.jobs.get(i))
                            {
                                return self.control(Control::Select(job.id.clone()));
                            }
                        }
                        (Page::Folded, keyboard::Key::Named(keyboard::key::Named::Enter)) => {
                            return self.show(Page::Main)
                        }
                        _ => {}
                    }
                }
                if key == keyboard::Key::Named(keyboard::key::Named::Escape) {
                    if self.page == Page::Ai {
                        return self.show(Page::Settings);
                    }
                    if self.page != Page::Main {
                        return self.control(Control::Page(Page::Main));
                    }
                    return self.close();
                }
            }
            Message::Finished(id, outcome) if self.card.active == Some(id) => {
                if self.page!=Page::Video && self.book.finish_drag(id, outcome, now).is_none() {
                    return Task::none();
                }
                self.status = match outcome {
                    Outcome::Dropped => self.lang.dropped(),
                    Outcome::Cancelled => self.lang.drop_cancelled(),
                    Outcome::Failed => self.lang.drop_failed(),
                };
                self.last_input = now;
                if self.card.complete(id) {
                    return self.close_card();
                }
            }
            Message::Close(id) if id == current => return self.close(),
            Message::Closed(id) if id == current => {
                self.recording = None;
                self.card.phase = Phase::Dormant;
                self.pointer = false;
                self.editor = None;
                self.thumbnails.clear();
                if self.fixtures {
                    return iced::exit();
                }
                if let Some(ticket) = self.capture_after_close.take() {
                    return self.select(ticket);
                }
                if let Some(action) = self.deferred.take() {
                    self.pending_tray = None;
                    return self.invoke(action);
                }
                if let Some((x, y)) = self.pending_tray.take() {
                    return self.toggle_tray(x, y);
                }
                #[cfg(unix)]
                if self.pending_settings && self.work.is_none() {
                    self.pending_settings = false;
                    return self.show(Page::Settings);
                }
                if !self.reachable() && self.work.is_none() {
                    return self.show(Page::Settings);
                }
            }
            Message::Selected(id, response) => return self.selected(id, response),
            Message::Text(id, result) => return self.finish_text(id, result),
            Message::SavedCapture(id, result, failed) if self.work == Some((id, work::Kind::Capture)) => {
                let task = self.complete_work(id, result);
                if failed { self.status = self.lang.archive_failed(); }
                return task;
            }
            Message::Recorded(id, result) if self.work == Some((id, work::Kind::Capture)) => {
                #[cfg(any(windows, target_os = "linux"))]
                { self.tools.series = None; }
                match result {
                    #[cfg(any(windows, target_os = "linux"))]
                    Ok(None) => {
                        self.book.abort(id);
                        self.work = None;
                        self.status = self.lang.gif_saved();
                        return self.show(Page::Tools);
                    }
                    Err(Code::InvalidSelection) => {
                        let task = self.complete_work(id, Err(Code::InvalidSelection));
                        self.status = self.lang.series_failed();
                        return task;
                    }
                    other => return self.selected(id, other.and_then(|picture| picture.ok_or(Code::CaptureFailed))),
                }
            }
            Message::Completed(id, response) => return self.complete_work(id, response),
            // Ready precedes the first paint on some compositors. Only inspect the
            // synthetic card, allowing a slow renderer several ticks to warm up.
            #[cfg(debug_assertions)]
            Message::Tick if self.fixtures && self.card.phase == Phase::Ready
                && std::env::var("SNAPPERDROP_FIXTURE_SMOKE").as_deref() == Ok("1") =>
            {
                assert_eq!(Some(self.thumbnails.len()), crate::fixture_count());
                return window::screenshot(current).map(|frame| {
                    Message::FixtureFrame(frame.size.width > 0 && frame.size.height > 0
                        && frame.rgba.chunks_exact(4).any(|pixel| pixel != &frame.rgba[..4]))
                });
            }
            #[cfg(debug_assertions)]
            Message::FixtureFrame(painted) if self.fixtures => {
                if painted {
                    return self.close();
                }
                assert!(now.duration_since(self.last_input) < Duration::from_secs(10), "Blank card");
            }
            Message::Tick => return self.tick(now),
            _ => {}
        }
        Task::none()
    }

    fn tick(&mut self, now: Instant) -> Task<Message> {
        if let Some(task)=self.video_tick(){return task;}
        if self.mcp_expired(now) {
            self.dismiss_mcp(crate::mcp::Failure::Expired);
            self.status = self.lang.ai_expired();
            return self.show(Page::Main);
        }
        #[cfg(windows)]
        if self.windows.recover_at.is_some_and(|deadline| now >= deadline) {
            self.windows.recover_at = None;
            if !self.reachable()
                && self.card.phase == Phase::Dormant
                && self.work.is_none()
                && self.book.idle().is_ok()
            {
                return self.show(Page::Settings);
            }
        }
        if self.book.expire(now).is_some() {
            self.card.gesture = None;
            self.status = self.lang.expired_removed();
            if self.card.phase == Phase::Ready {
                let same_job = self
                    .job
                    .as_ref()
                    .is_some_and(|j| self.book.snapshot(now).active_job_id.as_ref() == Some(&j.id));
                return self.show(if same_job || self.page==Page::Video { self.page } else { Page::Main });
            }
            self.refresh();
            self.thumbnails.clear();
        }
        self.retire(now);
        if self.page == Page::Main
            && self.job.is_some()
            && self.book.idle().is_ok()
            && now.saturating_duration_since(self.last_input) >= Duration::from_secs(4)
        {
            self.status = "";
        }
        if self.should_fold(now) {
            return self.show(Page::Folded);
        }
        Task::none()
    }

    fn should_fold(&self, now: Instant) -> bool {
        !self.fixtures
            && self.card.phase == Phase::Ready
            && self.page == Page::Main
            && !self.menu_open
            && self.popup.is_none()
            && self.job.is_some()
            && !self.pointer
            && self.card.gesture.is_none()
            && self.book.idle().is_ok()
            && now.duration_since(self.last_input) >= Duration::from_secs(6)
    }

    fn close(&mut self) -> Task<Message> {
        if self.video.busy(){return self.video_close(false);}
        if self.work.is_some() || self.card.phase == Phase::Dormant {
            return Task::none();
        }
        self.dismiss_mcp(crate::mcp::Failure::Cancelled);
        if !self.fixtures && !self.reachable() {
            self.status = self.lang.unreachable();
            if self.card.active.is_none() {
                return self.show(Page::Settings);
            }
            return Task::none();
        }
        if self.card.request_close() {
            self.close_card()
        } else {
            Task::none()
        }
    }

    fn close_card(&self) -> Task<Message> {
        #[cfg(target_os = "linux")]
        native::wayland::detach();
        window::close(self.card.key.id)
    }

    fn system_shortcuts(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.desktop.as_ref().is_some_and(|d| d.service.system_shortcuts());
        #[cfg(not(target_os = "linux"))]
        false
    }

    fn shortcut_label(&self, which: Binding) -> String {
        #[cfg(target_os = "linux")]
        if let Some(i) = which.index().filter(|_| self.system_shortcuts()) {
            return self
                .desktop
                .as_ref()
                .and_then(|d| d.service.label(i))
                .unwrap_or_else(|| self.lang.unbound().into());
        }
        let key=self.prefs.get(which);
        if key==Shortcut::NONE {self.lang.unbound().to_owned()}else{key.label()}
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        if let Some(session)=&self.video.session{session.stop();}
        let now = Instant::now();
        core::release(&self.root, self.book.close(now), now);
    }
}
