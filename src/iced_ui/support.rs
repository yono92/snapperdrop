//! Version-aware, local-only support actions. No event may carry arbitrary text.
use super::*;
use crate::storage::cleanup::Usage;
use serde::Serialize;
use std::{collections::VecDeque, io::Write, path::Path};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Section {
    Hub,
    Welcome,
    Guide,
    Notes,
    Disk,
    Diagnostics,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Intent {
    Hub,
    Guide,
    Notes,
    Disk,
    Review,
    Save,
    Folder,
    Clean,
    Skip,
    Take,
    Settings,
    Locale(Locale),
    Bug,
    Feature,
    Offer,
    Releases,
}
#[derive(Clone)]
pub(super) enum Event {
    Scan(u64, Result<Arc<Usage>, Code>),
    Removed(u64, Result<(u64, usize), Code>),
    Saved(u64, Result<(), Code>),
}
#[derive(Clone, Copy, Serialize)]
enum ActionKind {
    Capture,
    Processing,
    Video,
    Export,
    Transfer,
    Update,
    Cleanup,
}
#[derive(Clone, Copy, Serialize)]
struct Entry {
    operation: ActionKind,
    error: Option<Code>,
}
#[derive(Default)]
pub(super) struct State {
    events: VecDeque<Entry>,
    pub preview: String,
    pub usage: Option<Arc<Usage>>,
    pub removed: Option<(u64, usize)>,
    pub pending: bool,
    pub saved: bool,
    pub failed: bool,
    pub focus: Option<usize>,
    generation: u64,
}
fn current_version() -> [u32; 4] {
    [
        env!("CARGO_PKG_VERSION_MAJOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_MINOR").parse().unwrap(),
        env!("CARGO_PKG_VERSION_PATCH").parse().unwrap(),
        env!("CARGO_PKG_VERSION_PRE")
            .strip_prefix("preview.")
            .and_then(|s| s.parse().ok())
            .unwrap_or(u32::MAX),
    ]
}
pub(super) fn installation() -> &'static str {
    #[cfg(windows)]
    {
        use crate::platform::native::integration::{package, Package};
        if package() == Package::Store {
            return "Microsoft Store";
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(kind) = crate::updates::linux_install() {
        return kind;
    }
    if crate::updates::portable() {
        "ZIP"
    } else {
        "Local"
    }
}
impl State {
    pub fn leave(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.usage = None;
        self.preview.clear();
        self.removed = None;
        self.pending = false;
        self.saved = false;
        self.failed = false;
        self.focus = None;
    }
    fn log(&mut self, operation: ActionKind, error: Option<Code>) {
        if self.events.len() == 100 {
            self.events.pop_front();
        }
        self.events.push_back(Entry { operation, error });
    }
    pub fn observe(&mut self, event: &Message) {
        use ActionKind::*;
        match event {
            Message::Selected(_, result) => self.log(Capture, result.as_ref().err().copied()),
            Message::Completed(_, result) | Message::SavedCapture(_, result, _) => {
                self.log(Processing, result.as_ref().err().copied())
            }
            Message::Video(video::Event::Done(_, r)) => self.log(Video, r.as_ref().err().copied()),
            Message::Video(video::Event::Edited(_, r)) => self.log(Export, r.as_ref().err().copied()),
            Message::Finished(_, outcome) => self.log(
                Transfer,
                match outcome {
                    Outcome::Dropped => None,
                    Outcome::Cancelled => Some(Code::Cancelled),
                    Outcome::Failed => Some(Code::DragFailed),
                },
            ),
            Message::Update(updates::Event::Checked(value)) => self.log(
                Update,
                value
                    .as_ref()
                    .is_none_or(|check| check.failed)
                    .then_some(Code::FileUnavailable),
            ),
            Message::Help(Event::Removed(_, r)) => self.log(Cleanup, r.as_ref().err().copied()),
            _ => {}
        }
    }
    fn json(&self, prefs: Preferences) -> String {
        serde_json::to_string_pretty(&serde_json::json!({
            "schema":1,"version":env!("CARGO_PKG_VERSION"),"os":std::env::consts::OS,
            "arch":std::env::consts::ARCH,"install":installation(),"locale":prefs.locale,
            "format":prefs.video_format,"encoder_preference":prefs.video_mode,
            "events":self.events
        }))
        .expect("fixed report schema")
    }
}
fn export(dir: &Path, report: &str) -> Result<(), Code> {
    if !dir.is_absolute() || report.is_empty() {
        return Err(Code::InvalidSelection);
    }
    let fail = |_: std::io::Error| Code::StorageFailed;
    std::fs::create_dir_all(dir).map_err(fail)?;
    if !cleanup::directory(dir) {
        return Err(Code::StorageFailed);
    }
    let mut f = tempfile::Builder::new()
        .prefix(".report-")
        .tempfile_in(dir)
        .map_err(fail)?;
    f.write_all(report.as_bytes()).map_err(fail)?;
    f.as_file().sync_all().map_err(fail)?;
    let name = format!(
        "SnapperDrop-{}.json",
        f.path()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .trim_start_matches('.')
    );
    f.persist_noclobber(dir.join(name))
        .map_err(|_| Code::StorageFailed)?;
    Ok(())
}
fn open_link(url: &str) -> Result<(), Code> {
    if !url.starts_with("https://github.com/yono92/snapperdrop/") {
        return Err(Code::InvalidSelection);
    }
    #[cfg(windows)]
    {
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let link = windows::core::HSTRING::from(url);
        // SAFETY: fixed GitHub URLs or a validated release version, no shell arguments.
        let handle =
            unsafe { ShellExecuteW(None, windows::core::w!("open"), &link, None, None, SW_SHOWNORMAL) };
        if handle.0 as isize <= 32 {
            return Err(Code::WindowFailed);
        }
    }
    #[cfg(unix)]
    std::process::Command::new(if cfg!(target_os = "macos") {
        "/usr/bin/open"
    } else {
        "/usr/bin/xdg-open"
    })
    .arg(url)
    .spawn()
    .map_err(|_| Code::WindowFailed)?;
    Ok(())
}
impl Trial {
    pub(super) fn start_page(&mut self) -> Page {
        if self.fixtures
            || self.desktop.is_none()
            || std::env::args_os().len() != 1
            || std::env::var_os("SNAPPERDROP_ROLLBACK").is_some()
        {
            return Page::Main;
        }
        self.page_for_settings()
    }

    pub(super) fn page_for_settings(&mut self) -> Page {
        match Preferences::read(self.settings_file.as_deref()) {
            Ok(None) => Page::Support(Section::Welcome),
            Ok(Some(p)) if p.notes_version.is_none_or(|v| v < current_version()) => {
                Page::Support(Section::Notes)
            }
            Err(_) => {
                self.status = self.lang.bad_preferences();
                Page::Main
            }
            _ => Page::Main,
        }
    }
    fn acknowledge_notes(&mut self) {
        let mut prefs = self.prefs;
        prefs.guide_seen = true;
        prefs.notes_version = Some(current_version().max(prefs.notes_version.unwrap_or_default()));
        if prefs.save(self.settings_file.as_deref()).is_ok() {
            self.prefs = prefs;
        } else {
            self.help.failed = true;
        }
    }
    pub(super) fn back_action(&self) -> Control {
        match self.page {
            Page::Support(Section::Welcome | Section::Notes) => Control::Help(Intent::Skip),
            Page::Support(Section::Hub) | Page::Ai => Control::Page(Page::Settings),
            Page::Support(_) => Control::Help(Intent::Hub),
            _ => Control::Page(Page::Main),
        }
    }
    pub(super) fn help_event(&mut self, event: Event) -> Task<Message> {
        use self::Event::*;
        let gen = match &event {
            Scan(g, _) | Removed(g, _) | Saved(g, _) => *g,
        };
        if gen != self.help.generation || !self.help.pending {
            return Task::none();
        }
        self.help.pending = false;
        self.help.focus = None;
        match event {
            Scan(_, Ok(usage)) => self.help.usage = Some(usage),
            Removed(_, Ok(result)) => {
                self.help.removed = Some(result);
                return self.scan_disk();
            }
            Saved(_, Ok(())) => self.help.saved = true,
            _ => self.help.failed = true,
        }
        Task::none()
    }
    fn scan_disk(&mut self) -> Task<Message> {
        let root = self.root.clone();
        let settings = self.settings_file.clone();
        self.help.pending = true;
        self.help.usage = None;
        let gen = self.help.generation;
        work::background(
            move || Ok(Arc::new(Usage::scan(&root, settings.as_deref()))),
            move |r| Message::Help(Event::Scan(gen, r)),
        )
    }
    pub(super) fn help_intent(&mut self, i: Intent) -> Task<Message> {
        use Intent::*;
        use Section as S;
        if self.work.is_some() || self.mcp.is_some() || self.video.busy() {
            return Task::none();
        }
        let page = self.page;
        let gen = self.help.generation;
        self.help.failed = false;
        let result = match i {
            Hub => return self.show(Page::Support(S::Hub)),
            Guide => return self.show(Page::Support(S::Guide)),
            Notes => return self.show(Page::Support(S::Notes)),
            Skip | Settings | Take if matches!(page, Page::Support(_)) => {
                if matches!(page, Page::Support(S::Welcome | S::Notes)) {
                    self.acknowledge_notes();
                    if self.help.failed {
                        return Task::none();
                    }
                }
                if i == Settings {
                    return self.show(Page::Settings);
                }
                if i == Take {
                    #[cfg(windows)]
                    return self.capture(false);
                    #[cfg(unix)]
                    return self.show(Page::Pick(false));
                }
                return self.show(Page::Main);
            }
            Locale(lang) if matches!(page, Page::Support(S::Welcome | S::Guide)) => {
                self.lang = lang.language();
                self.prefs.locale = lang;
                if page == Page::Support(S::Guide) {
                    self.save_preferences()
                }
                return Task::none();
            }
            Review => {
                let task = self.show(Page::Support(S::Diagnostics));
                self.help.preview = self.help.json(self.prefs);
                return task;
            }
            Disk if !self.help.pending => {
                let task = self.show(Page::Support(S::Disk));
                self.help.removed = None;
                return Task::batch([task, self.scan_disk()]);
            }
            Clean if page == Page::Support(S::Disk) && !self.help.pending => {
                let Some(usage) = self.help.usage.take() else {
                    return Task::none();
                };
                let root = self.root.clone();
                self.help.pending = true;
                return work::background(
                    move || Ok(usage.apply(&root)),
                    move |r| Message::Help(Event::Removed(gen, r)),
                );
            }
            Save | Folder if page == Page::Support(S::Diagnostics) && !self.help.pending => {
                let Some(dir) = self
                    .settings_file
                    .as_ref()
                    .and_then(|p| p.parent())
                    .map(|d| d.join("Diagnostics"))
                else {
                    self.help.failed = true;
                    return Task::none();
                };
                if i == Save {
                    let report = self.help.preview.clone();
                    self.help.pending = true;
                    return work::background(
                        move || export(&dir, &report),
                        move |r| Message::Help(Event::Saved(gen, r)),
                    );
                }
                crate::platform::local_tools::open_folder(&dir)
            }
            Offer => self
                .updater
                .release_notes()
                .ok_or(Code::InvalidSelection)
                .and_then(|url| open_link(&url)),
            Releases => open_link("https://github.com/yono92/snapperdrop/releases"),
            Bug => open_link("https://github.com/yono92/snapperdrop/issues/new?template=bug_report.md"),
            Feature => {
                open_link("https://github.com/yono92/snapperdrop/issues/new?template=feature_request.md")
            }
            _ => return Task::none(),
        };
        self.help.failed = result.is_err();
        if self.help.failed && page == Page::Settings {
            self.notice = self.lang.support_error()
        }
        Task::none()
    }
}

impl Trial {
    pub(super) fn help_choices(&self) -> Vec<(&'static str, Control)> {
        use Intent::*;
        let l = self.lang;
        let h = Control::Help;
        let mut choices = match self.page {
            Page::Support(Section::Hub) => vec![
                (l.quick_guide(), h(Guide)),
                (l.disk_title(), h(Disk)),
                (l.diag_title(), h(Review)),
                (l.whats_new(), h(Notes)),
                (l.issue_bug(), h(Bug)),
                (l.issue_idea(), h(Feature)),
            ],
            Page::Support(Section::Welcome | Section::Guide) => vec![
                ("한국어", h(Locale(crate::preferences::Locale::Korean))),
                ("English", h(Locale(crate::preferences::Locale::English))),
                (l.first_photo(), h(Take)),
                (l.settings(), h(Settings)),
            ],
            Page::Support(Section::Notes) => vec![(l.all_changes(), h(Releases))],
            Page::Support(Section::Disk) if !self.help.pending => {
                let mut items = vec![(l.disk_refresh(), h(Disk))];
                if self.help.usage.as_ref().is_some_and(|u| u.eligible > 0) {
                    items.push((l.disk_confirm(), h(Clean)))
                }
                items
            }
            Page::Support(Section::Diagnostics) if !self.help.pending => {
                if self.help.saved {
                    vec![(l.diag_open(), h(Folder))]
                } else {
                    vec![(l.diag_save(), h(Save))]
                }
            }
            Page::Support(_) => vec![],
            Page::Main => {
                let mut items = vec![
                    (l.capture(), Control::Capture(false)),
                    (l.video(), Control::Video(video::Intent::Open)),
                    (l.recent(), Control::Page(Page::History)),
                    (l.settings(), Control::Page(Page::Settings)),
                    (l.help_title(), h(Hub)),
                ];
                if let Some(job) = self.job.as_ref().filter(|j| !j.photos.is_empty() && j.result.is_none()) {
                    let label = if job.photos.len() == 1 { l.edit() } else { l.combine() };
                    items.push((label, Control::Edit(editor::Command::Open)));
                }
                return items;
            }
            Page::Editor => {
                use crate::domain::composition::{Layout, Tool};
                use editor::Command as E;
                let Some(ed) = &self.editor else { return vec![] };
                let edit = Control::Edit;
                let mut items = Vec::new();
                let count = self.thumbnails.len();
                if count > 1 {
                    let names = match self.lang {
                        Language::English => ["Image 1", "Image 2", "Image 3", "Image 4", "Image 5"],
                        Language::Korean => ["이미지 1", "이미지 2", "이미지 3", "이미지 4", "이미지 5"],
                    };
                    for (i, name) in names.into_iter().take(count).enumerate() {
                        items.push((name, edit(E::Single(i))));
                    }
                    items.push((l.horizontal(), edit(E::Layout(Layout::Horizontal))));
                    items.push((l.vertical(), edit(E::Layout(Layout::Vertical))));
                }
                let apply = match ed.layout() {
                    Layout::Single => l.apply(),
                    Layout::Horizontal => l.join_h(),
                    Layout::Vertical => l.join_v(),
                };
                items.extend([
                    (l.mask(), edit(E::Tool(Tool::Mask))),
                    (l.arrow(), edit(E::Tool(Tool::Arrow))),
                    (l.edit_point(), edit(E::SetPoint)),
                    (l.undo(), edit(E::Undo)),
                    (l.redo(), edit(E::Redo)),
                    (apply, edit(E::Apply)),
                    (l.cancel_edit(), self.back_action()),
                ]);
                return items;
            }
            Page::Settings => {
                let mut items = vec![
                    (l.help_title(), h(Hub)),
                    ("한국어", Control::Language(crate::preferences::Locale::Korean)),
                    ("English", Control::Language(crate::preferences::Locale::English)),
                    (l.ai_title(), Control::Page(Page::Ai)),
                ];
                if self.updater.available() {
                    items.push((l.whats_new(), h(Offer)))
                }
                items
            }
            Page::AiRequest => {
                let Some(p) = &self.mcp else { return vec![] };
                let id = p.request.id;
                let mut items = vec![(l.cancel(), Control::Ai(ai::Intent::Cancel(id)))];
                match &p.stage {
                    ai::Stage::Ask => items.push((l.ai_start(), Control::Ai(ai::Intent::Start(id)))),
                    ai::Stage::VideoAsk(_) => {
                        items.push((l.video_frames(), Control::Ai(ai::Intent::PrepareVideo(id, false))));
                        items.push((l.video_clip(), Control::Ai(ai::Intent::PrepareVideo(id, true))));
                    }
                    ai::Stage::Review(..) | ai::Stage::VideoReview(..) => {
                        items.push((l.ai_share(), Control::Ai(ai::Intent::Send(id))))
                    }
                    _ => {}
                }
                return items;
            }
            Page::Video if self.video.session.is_some() => {
                use crate::storage::video::Stage;
                use video::Intent as V;
                let v = Control::Video;
                let stage = self.video.session.as_ref().unwrap().stage();
                return match stage {
                    Stage::Ready if !self.video.preparing => {
                        vec![(l.cancel(), v(V::Cancel)), (l.video_start(), v(V::Start))]
                    }
                    Stage::Live | Stage::Paused if !self.video.preparing => {
                        let first = if self.video.confirm {
                            (l.video_back(), v(V::Continue))
                        } else if stage == Stage::Live {
                            (l.video_pause(), v(V::Pause))
                        } else {
                            (l.video_resume(), v(V::Pause))
                        };
                        vec![first, (l.video_stop(), v(V::Stop))]
                    }
                    _ => Vec::new(),
                };
            }
            Page::Video if !self.video.editing => {
                use crate::storage::video::{Format, Mode};
                use video::Intent as V;
                let v = Control::Video;
                if self.video.setup || self.video.movie.is_none() {
                    let mut items = vec![
                        ("MP4", v(V::Output(Format::Mp4))),
                        ("WebM", v(V::Output(Format::WebM))),
                    ];
                    if self.prefs.video_format == Format::Mp4 {
                        items.extend([
                            (l.v_auto(), v(V::Encoding(Mode::Auto))),
                            (l.v_cpu(), v(V::Encoding(Mode::Software))),
                            (l.v_gpu(), v(V::Encoding(Mode::Hardware))),
                        ])
                    }
                    use crate::storage::video::Rate as Level;
                    items.extend([
                        ("15 FPS", v(V::Rate(Level::Low))),
                        ("30 FPS", v(V::Rate(Level::Standard))),
                        ("60 FPS", v(V::Rate(Level::High))),
                        (l.video_small(), v(V::Quality(Level::Low))),
                        (l.video_normal(), v(V::Quality(Level::Standard))),
                        (l.video_best(), v(V::Quality(Level::High))),
                        (l.video_mic(), v(V::Mic)),
                        (l.video_audio(), v(V::System)),
                    ]);
                    if !crate::storage::video::available() {
                        items.push((l.open_folder(), v(V::Folder)));
                        items.push((l.back(), self.back_action()));
                        return items;
                    }
                    #[cfg(target_os = "linux")]
                    let (area, window, screen) = if native::wayland() {
                        (
                            self.video.crop.is_some_and(|crop| crop != [0; 4]),
                            self.video.crop.is_none(),
                            self.video.crop.is_none(),
                        )
                    } else {
                        (!self.video.navigation, true, !self.video.navigation)
                    };
                    #[cfg(not(target_os = "linux"))]
                    let (area, window, screen) = (true, true, true);
                    if area {
                        items.push((l.area(), v(V::Pick(native::CaptureTarget::Area))))
                    }
                    if window {
                        items.push((l.window(), v(V::Pick(native::CaptureTarget::Window))))
                    }
                    if screen {
                        items.push((l.video_display(), v(V::Pick(native::CaptureTarget::Screen))))
                    }
                    if self.video.movie.is_some() {
                        items.push((l.video_recent(), v(V::Recent)));
                    }
                    items.push((l.open_folder(), v(V::Folder)));
                    items
                } else {
                    let mut items = vec![
                        (l.video_play(), v(V::Play)),
                        (l.open_folder(), v(V::Folder)),
                        (l.video(), v(V::New)),
                    ];
                    if self.video.movie.as_ref().is_some_and(|m| m.format != Format::Gif) {
                        items.extend([
                            (l.video_seek(), v(V::Seek(self.video.seek))),
                            (l.video_from(), v(V::From(self.video.start))),
                            (l.video_to(), v(V::To(self.video.end))),
                            (l.v_mp4(), v(V::Trim(Format::Mp4))),
                            (l.v_webm(), v(V::Trim(Format::WebM))),
                            ("GIF", v(V::Trim(Format::Gif))),
                        ]);
                    }
                    if let (Some(original), Some(movie)) = (&self.video.original, &self.video.movie) {
                        if original.path != movie.path {
                            items.push((l.video_original(), v(V::Original)));
                        }
                    }
                    items
                }
            }
            #[cfg(unix)]
            Page::Pick(_) => {
                let mut items = vec![
                    (l.window(), Control::Pick(native::CaptureTarget::Window)),
                    (l.video_screen(), Control::Pick(native::CaptureTarget::Screen)),
                ];
                items.insert(0, (l.area(), Control::Pick(native::CaptureTarget::Area)));
                items
            }
            _ => return vec![],
        };
        let label = if self.page == Page::Support(Section::Welcome) {
            l.skip_guide()
        } else {
            l.back()
        };
        choices.push((label, self.back_action()));
        choices
    }
    pub(super) fn choice_state(&self, control: &Control) -> Option<bool> {
        use video::Intent as V;
        match control {
            Control::Edit(editor::Command::Single(i)) => self.editor.as_ref().map(|e| {
                e.layout() == crate::domain::composition::Layout::Single && e.index == *i
            }),
            Control::Edit(editor::Command::Layout(layout)) => self.editor.as_ref().map(|e| e.layout() == *layout),
            Control::Edit(editor::Command::Tool(tool)) => self.editor.as_ref().map(|e| e.tool == *tool),
            Control::Video(V::Mic) => Some(self.video.mic),
            Control::Video(V::System) => Some(self.video.system),
            Control::Video(V::Output(f)) => Some(*f == self.prefs.video_format),
            Control::Video(V::Encoding(m)) => Some(*m == self.prefs.video_mode),
            Control::Video(V::Rate(r)) => Some(*r == self.prefs.video_fps),
            Control::Video(V::Quality(q)) => Some(*q == self.prefs.video_quality),
            Control::Language(locale) | Control::Help(Intent::Locale(locale)) => {
                Some(*locale == self.prefs.locale)
            }
            _ => None,
        }
    }

    pub(super) fn time_range(&self, control: &Control) -> Option<(u32, u32, u32)> {
        let Control::Video(intent) = control else { return None };
        let length = video::millis(self.video.movie.as_ref()?.duration);
        self.video.time_range(*intent, length)
    }

    pub(super) fn adjust_time(&mut self, control: &Control, delta: i32) -> Option<Task<Message>> {
        use video::Intent::*;
        let (value, min, max) = self.time_range(control)?;
        let next = value.saturating_add_signed(delta).clamp(min, max);
        let Control::Video(intent) = control else { return None };
        let adjustment = match intent {
            From(_) => From(next),
            To(_) => To(next),
            Seek(_) => Seek(next),
            _ => return None,
        };
        Some(self.video_intent(adjustment))
    }

    pub(super) fn focus_label(&self) -> Option<String> {
        let index = self.help.focus?;
        let entries = self.help_choices();
        let (label, control) = entries.get(index)?;
        if let Some((value, _, _)) = self.time_range(control) {
            return Some(format!("{label}  {:.3} s   ← →   0.1 s   Shift   1 s", value as f64 / 1000.));
        }
        let selected = self.choice_state(control);
        let role = match selected {
            Some(true) => self.lang.support_on(),
            Some(false) => self.lang.support_off(),
            None => self.lang.support_button(),
        };
        Some(format!(
            "{} / {}   ·   {}   ·   {}",
            index + 1,
            entries.len(),
            label,
            role
        ))
    }
    pub(super) fn support_key(
        &mut self,
        key: &keyboard::Key,
        mods: keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        use keyboard::{
            key::Named::{Enter, Escape, Space, Tab, F1},
            Key::Named,
        };
        if mods.control() || mods.alt() || mods.logo() {
            return None;
        }
        if matches!(key, Named(F1)) && matches!(self.page, Page::Main | Page::Settings | Page::Support(_)) {
            return Some(self.control(Control::Help(Intent::Hub)));
        }
        if matches!(key, Named(Escape)) && matches!(self.page, Page::Support(_) | Page::AiRequest) {
            if let Some(p) = &self.mcp {
                return Some(self.control(Control::Ai(ai::Intent::Cancel(p.request.id))));
            }
            return Some(self.control(self.back_action()));
        }
        if matches!(key, Named(Tab)) {
            let len = self.help_choices().len();
            if len == 0 {
                return None;
            }
            let focus = match (self.help.focus, mods.shift()) {
                (None, false) => 0,
                (None, true) => len - 1,
                (Some(n), false) => (n + 1) % len,
                (Some(n), true) => (n + len - 1) % len,
            };
            self.help.focus = Some(focus);
            return Some(Task::none());
        }
        if self.page == Page::Video {
            use keyboard::key::Named::{ArrowLeft, ArrowRight};
            if matches!(key, Named(ArrowLeft | ArrowRight | Enter | Space)) {
                let index = self.help.focus?;
                let (_, control) = self.help_choices().into_iter().nth(index)?;
                if self.time_range(&control).is_some() {
                    let step = if mods.shift() { 1000 } else { 100 };
                    return match key {
                        Named(ArrowLeft) => self.adjust_time(&control, -step),
                        Named(ArrowRight) => self.adjust_time(&control, step),
                        _ => Some(self.video_intent(video::Intent::Refresh)),
                    };
                }
            }
        }
        if matches!(key, Named(Enter | Space)) {
            let index = self.help.focus.take()?;
            let (_, control) = self.help_choices().into_iter().nth(index)?;
            return Some(self.control(control));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_allowlisted_report_is_frozen_and_saved_once_per_export() {
        let mut state = State::default();
        let path = tempfile::tempdir().unwrap();
        for _ in 0..107 {
            state.log(ActionKind::Capture, Some(Code::PermissionDenied));
        }
        state.observe(&Message::Text(
            12,
            Ok("private clipboard /home/test token".into()),
        ));
        let snapshot = state.json(Preferences::default());
        let parsed: serde_json::Value = serde_json::from_str(&snapshot).unwrap();
        assert_eq!(parsed["events"].as_array().unwrap().len(), 100);
        assert!(!snapshot.contains("private") && !snapshot.contains("token") && !snapshot.contains("/home"));
        state.log(ActionKind::Export, None);
        assert_ne!(snapshot, state.json(Preferences::default()));
        export(path.path(), &snapshot).unwrap();
        let file = std::fs::read_dir(path.path()).unwrap().next().unwrap().unwrap();
        assert_eq!(std::fs::read_to_string(file.path()).unwrap(), snapshot);
    }
}
