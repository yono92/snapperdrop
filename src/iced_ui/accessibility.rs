//! Linux accessibility for the keyboard-operable card. AT-SPI actions return to
//! the UI thread. A reader never receives image pixels, file paths or input text.
use super::*;
use accesskit::{
    Action as Command, ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, Node,
    NodeId, Role as Kind, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use iced::futures::channel::mpsc;
use std::sync::Mutex;

const ROOT: NodeId = NodeId(1);

#[derive(Clone, Copy)]
pub(super) struct Request(NodeId, Command);

struct Handler(mpsc::Sender<Request>);

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        if request.target_tree == TreeId::ROOT
            && matches!(
                request.action,
                Command::Click | Command::Focus | Command::Increment | Command::Decrement
            )
        {
            let _ = self
                .0
                .try_send(Request(request.target_node, request.action));
        }
    }
}

struct Initial(Arc<Mutex<TreeUpdate>>);
impl ActivationHandler for Initial {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.lock().ok()?.clone())
    }
}

struct Deactivate;
impl DeactivationHandler for Deactivate {
    fn deactivate_accessibility(&mut self) {}
}

#[derive(PartialEq)]
struct Item {
    name: &'static str,
    checked: Option<bool>,
    range: Option<(u32, u32, u32)>,
    choice: bool,
    clickable: bool,
}

#[derive(PartialEq)]
struct Screen {
    key: Key,
    page: Page,
    seq: u64,
    title: &'static str,
    description: String,
    items: Vec<Item>,
    focus: Option<usize>,
}

impl Screen {
    fn read(app: &Trial) -> Self {
        use support::Section::*;
        let lang = app.lang;
        let title = match app.page {
            Page::Support(Welcome) => lang.welcome(),
            Page::Support(Guide) => lang.quick_guide(),
            Page::Support(Notes) => lang.whats_new(),
            Page::Support(Hub) => lang.help_title(),
            Page::Support(Disk) => lang.disk_title(),
            Page::Support(Diagnostics) => lang.diag_title(),
            Page::Editor => lang.edit_image(),
            Page::Settings => lang.settings(),
            Page::Video => lang.video(),
            Page::History => lang.recent(),
            Page::Pick(_) => lang.capture(),
            Page::Ai | Page::AiRequest => lang.ai_title(),
            _ => "SnapperDrop",
        };
        let description = match app.page {
            Page::Support(Welcome | Guide) => {
                format!(
                    "{} {} {}",
                    lang.guide_copy(),
                    lang.guide_linux(),
                    lang.guide_keys()
                )
            }
            Page::Editor => app.editor.as_ref().map(|e| {
                format!("{} {} {} {}", lang.edit_keys(), lang.layout_warning(),
                    e.hint(lang), lang.marks(e.size.0, e.size.1, e.count()))
            }).unwrap_or_default(),
            Page::Video if !app.video.setup && app.video.movie.is_some()
                && app.video.session.is_none() => lang.trim_keys().into(),
            Page::Support(Diagnostics) => lang.diag_help().into(),
            Page::Support(Notes) => lang.release_summary().into(),
            Page::Support(Disk) => lang.disk_intro().into(),
            _ => lang.guide_keys().into(),
        };
        let items = app
            .help_choices()
            .into_iter()
            .map(|(name, control)| Item {
                name,
                checked: app.choice_state(&control),
                range: app.time_range(&control),
                choice: !matches!(
                    control,
                    Control::Video(video::Intent::Mic | video::Intent::System)
                ),
                // The local confirmation dialog owns MCP approval. A delayed
                // accessibility command must never approve another pending request.
                clickable: app.page != Page::AiRequest,
            })
            .collect();
        Self {
            key: app.card.key,
            page: app.page,
            seq: app.seq,
            title,
            description,
            items,
            focus: app.help.focus,
        }
    }

    fn same_targets(&self, other: &Self) -> bool {
        self.key == other.key
            && self.seq == other.seq
            && self.page == other.page
            && self.title == other.title
            && self.items.len() == other.items.len()
            && self
                .items
                .iter()
                .zip(&other.items)
                .all(|(a, b)| a.name == b.name && a.clickable == b.clickable)
    }

    fn tree(&self, base: u64) -> TreeUpdate {
        let mut root = Node::new(Kind::Window);
        root.set_label(self.title);
        root.set_description(self.description.clone());
        let mut nodes = Vec::new();
        let mut focus = ROOT;
        for (index, item) in self.items.iter().enumerate() {
            let id = NodeId(base + index as u64);
            root.push_child(id);
            let mut node = Node::new(match (item.checked, item.choice) {
                _ if item.range.is_some() => Kind::Slider,
                (None, _) => Kind::Button,
                (Some(_), true) => Kind::RadioButton,
                (Some(_), false) => Kind::CheckBox,
            });
            node.set_label(item.name);
            if let Some(on) = item.checked {
                node.set_toggled(if on { Toggled::True } else { Toggled::False });
            }
            node.add_action(Command::Focus);
            if let Some((value, min, max)) = item.range {
                node.set_numeric_value(f64::from(value) / 1000.);
                node.set_min_numeric_value(f64::from(min) / 1000.);
                node.set_max_numeric_value(f64::from(max) / 1000.);
                node.set_numeric_value_step(0.1);
                node.add_action(Command::Increment);
                node.add_action(Command::Decrement);
            } else if item.clickable {
                node.add_action(Command::Click);
            }
            if self.focus == Some(index) {
                focus = id;
            }
            nodes.push((id, node));
        }
        nodes.insert(0, (ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }
}

pub(super) struct Bridge {
    adapter: accesskit_unix::Adapter,
    current: Arc<Mutex<TreeUpdate>>,
    screen: Screen,
    base: u64,
}

impl Bridge {
    fn reserve(screen: &Screen) -> u64 {
        static NEXT: AtomicU64 = AtomicU64::new(2);
        NEXT.fetch_add(screen.items.len() as u64 + 1, Ordering::Relaxed)
    }
    fn open(screen: Screen) -> (Self, Task<Message>) {
        let base = Self::reserve(&screen);
        let current = Arc::new(Mutex::new(screen.tree(base)));
        let (sender, receiver) = mpsc::channel(16);
        let mut adapter =
            accesskit_unix::Adapter::new(Initial(current.clone()), Handler(sender), Deactivate);
        adapter.update_window_focus_state(true);
        (
            Self {
                adapter,
                current,
                screen,
                base,
            },
            Task::run(receiver, Message::Reader),
        )
    }

    fn sync(&mut self, next: Screen) {
        if self.screen == next {
            return;
        }
        if !self.screen.same_targets(&next) {
            self.base = Self::reserve(&next);
        }
        self.screen = next;
        let tree = self.screen.tree(self.base);
        if let Ok(mut current) = self.current.lock() {
            *current = tree.clone();
        }
        self.adapter.update_if_active(|| tree);
    }
}

impl Trial {
    pub(super) fn sync_reader(&mut self, focused: Option<bool>) -> Task<Message> {
        if self.desktop.is_none() || self.card.phase != Phase::Ready || self.popup.is_some() {
            self.reader = None;
            return Task::none();
        }
        let next = Screen::read(self);
        if let Some(reader) = self.reader.as_mut() {
            if let Some(value) = focused {
                reader.adapter.update_window_focus_state(value);
            }
            reader.sync(next);
            Task::none()
        } else {
            let (reader, task) = Bridge::open(next);
            self.reader = Some(reader);
            task
        }
    }

    pub(super) fn reader_action(&mut self, Request(id, action): Request) -> Task<Message> {
        let Some(reader) = &self.reader else {
            return Task::none();
        };
        let Some(index) = id.0.checked_sub(reader.base).map(|i| i as usize) else {
            return Task::none();
        };
        if self.card.phase != Phase::Ready
            || self.card.active.is_some()
            || self.popup.is_some()
            || !reader.screen.same_targets(&Screen::read(self))
        {
            return Task::none();
        }
        let Some(item) = reader.screen.items.get(index) else {
            return Task::none();
        };
        if action == Command::Focus {
            self.help.focus = Some(index);
        } else if item.range.is_some() && matches!(action, Command::Increment | Command::Decrement) {
            if let Some((_, control)) = self.help_choices().into_iter().nth(index) {
                let step = if action == Command::Increment { 100 } else { -100 };
                self.help.focus = Some(index);
                return self.adjust_time(&control, step).unwrap_or_else(Task::none);
            }
        } else if action == Command::Click && item.clickable && item.range.is_none() {
            if let Some((_, control)) = self.help_choices().into_iter().nth(index) {
                return self.update_card(Message::Control(self.card.key, self.seq, control));
            }
        }
        Task::none()
    }
}

#[cfg(test)]
pub(super) fn assert_editor_tree(app: &Trial) {
    let screen = Screen::read(app);
    let base = Bridge::reserve(&screen);
    let tree = screen.tree(base);
    let count = |role| tree.nodes.iter().filter(|(_, n)| n.role() == role).count();
    assert_eq!(tree.nodes.len(), screen.items.len() + 1);
    match app.page {
        Page::Editor => {
            assert_eq!(count(Kind::RadioButton), 6);
            assert_eq!(count(Kind::Button), 5);
            assert_eq!(screen.items.iter().filter(|x| x.checked == Some(true)).count(), 2);
        }
        Page::Video => {
            assert_eq!(count(Kind::Slider), 3);
            let ranges: Vec<_> = screen.items.iter().filter_map(|item| item.range).collect();
            assert_eq!(ranges, [(1000, 0, 2999), (100, 0, 1999), (2000, 101, 3000)]);
        }
        _ => panic!("Unexpected editor page"),
    }
}
