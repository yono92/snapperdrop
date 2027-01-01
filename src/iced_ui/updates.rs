use super::{Control, Language, Message, Page, Task, Trial};
use crate::updates::{self, Checked, Release, Staged};
use iced::futures::channel::oneshot;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Intent {
    Automatic(bool),
    Check,
    Download,
    Install,
}

#[derive(Clone)]
pub(super) enum Event {
    Timer,
    Checked(Option<Checked>),
    Downloaded(Option<Arc<Staged>>),
}

#[derive(Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Checking,
    Current,
    CheckFailed,
    Downloading,
    DownloadFailed,
    Restored,
}

#[derive(Default)]
pub(super) struct Updater {
    pub portable: bool,
    phase: Phase,
    offer: Option<Release>,
    staged: Option<Arc<Staged>>,
}

impl Updater {
    #[cfg(all(test, feature = "card-preview"))]
    pub fn preview_offer(&mut self) {
        self.offer = Some(
            serde_json::from_value(serde_json::json!({
                "version":"0.1.0-preview.5", "size":1, "sha256":"", "exe_sha256":"", "signature":""
            }))
            .unwrap(),
        );
    }

    #[cfg(all(test, feature = "card-preview"))]
    pub fn preview_ready(&mut self) {
        self.staged = Some(Arc::new(Staged::default()));
    }
    pub fn new() -> Self {
        Self {
            portable: updates::portable(),
            phase: if std::env::var_os("SNAPPERDROP_ROLLBACK").is_some() {
                Phase::Restored
            } else {
                Phase::Idle
            },
            ..Default::default()
        }
    }

    pub fn release_notes(&self)->Option<String>{self.offer.as_ref()?.notes_url()}
    pub fn available(&self) -> bool {
        self.portable && self.offer.is_some()
    }

    pub fn badge(&self, lang: Language) -> Option<String> {
        self.offer.as_ref().map(|_| lang.update_badge().into())
    }

    pub fn status(&self, lang: Language) -> String {
        if self.staged.is_some() {
            return lang.restart_warning().into();
        }
        match self.phase {
            Phase::Restored => lang.update_restored(),
            Phase::CheckFailed if self.offer.is_none() => lang.update_unavailable(),
            Phase::Downloading => lang.downloading(),
            Phase::DownloadFailed => lang.update_failed(),
            _ if self.offer.is_some() => {
                return format!("{}  v{}", lang.update_badge(), self.offer.as_ref().unwrap().version)
            }
            Phase::Checking => lang.checking(),
            Phase::Current => lang.up_to_date(),
            Phase::Idle | Phase::CheckFailed => lang.update_source(),
        }
        .into()
    }

    pub fn checking(&self) -> bool {
        self.phase == Phase::Checking
    }
    pub fn downloading(&self) -> bool {
        self.phase == Phase::Downloading
    }
    pub fn ready(&self) -> bool {
        self.staged.is_some()
    }
    pub fn can_check(&self) -> bool {
        !self.checking() && !self.downloading() && !self.ready()
    }
    pub fn can_download(&self) -> bool {
        self.can_check() && self.offer.is_some()
    }
}

fn background<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
    finish: fn(Option<T>) -> Event,
) -> Task<Message> {
    let (tx, rx) = oneshot::channel();
    let _ = std::thread::Builder::new().name("snapper-update".into()).spawn(move || {
        let _ = tx.send(job());
    });
    Task::perform(async move { rx.await.ok() }, move |value| Message::Update(finish(value)))
}

impl Trial {
    pub(super) fn check_updates(&mut self, manual: bool) -> Task<Message> {
        if self.fixtures
            || !self.updater.portable
            || !self.updater.can_check()
            || (!manual && (!self.prefs.auto_update_check || self.updater.phase == Phase::Restored))
        {
            return Task::none();
        }
        self.updater.phase = Phase::Checking;
        let path = self.settings_file.clone();
        background(move || updates::check(path.as_deref(), manual), Event::Checked)
    }

    pub(super) fn update_event(&mut self, event: Event) -> Task<Message> {
        match event {
            Event::Timer => return self.check_updates(false),
            Event::Checked(result) if self.updater.checking() => {
                let result = result.unwrap_or(Checked { offer: None, failed: true });
                self.updater.offer = result.offer;
                self.updater.phase = if result.failed { Phase::CheckFailed } else { Phase::Current };
            }
            Event::Downloaded(staged) if self.updater.downloading() => {
                self.updater.phase = if staged.is_some() { Phase::Idle } else { Phase::DownloadFailed };
                self.updater.staged = staged;
            }
            _ => {}
        }
        Task::none()
    }

    pub(super) fn update_intent(&mut self, intent: Intent) -> Task<Message> {
        if self.page != Page::Settings
            || self.fixtures
            || !self.updater.portable
            || self.card.active.is_some()
            || self.work.is_some()
            || self.binding.is_some()
        {
            return Task::none();
        }
        self.recording = None;
        self.notice = "";
        match intent {
            Intent::Automatic(on) => {
                self.prefs.auto_update_check = on;
                self.save_preferences();
                if on {
                    return self.check_updates(false);
                }
            }
            Intent::Check => return self.check_updates(true),
            Intent::Download if self.updater.can_download() => {
                let Some(release) = self.updater.offer.clone() else { return Task::none() };
                self.updater.phase = Phase::Downloading;
                return background(
                    move || updates::prepare(&release).ok().map(Arc::new),
                    |value| Event::Downloaded(value.flatten()),
                );
            }
            Intent::Install => {
                if let Some(stage) = &self.updater.staged {
                    if stage.launch().is_ok() {
                        return self.control(Control::Quit);
                    }
                    self.updater.staged = None;
                    self.updater.phase = Phase::DownloadFailed;
                }
            }
            _ => {}
        }
        Task::none()
    }
}
