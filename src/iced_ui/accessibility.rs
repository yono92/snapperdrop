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
            && matches!(request.action, Command::Click | Command::Focus)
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
                (None, _) => Kind::Button,
                (Some(_), true) => Kind::RadioButton,
                (Some(_), false) => Kind::CheckBox,
            });
            node.set_label(item.name);
            if let Some(on) = item.checked {
                node.set_toggled(if on { Toggled::True } else { Toggled::False });
            }
            node.add_action(Command::Focus);
            if item.clickable {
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
            self.base = Self::reserve(&self.screen);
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
        } else if action == Command::Click && item.clickable {
            if let Some((_, control)) = self.help_choices().into_iter().nth(index) {
                return self.update_card(Message::Control(self.card.key, self.seq, control));
            }
        }
        Task::none()
    }
}
