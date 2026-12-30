//! 미리보기에서만 표시를 그린다. 저장할 때 같은 배치를 원본 기준으로 다시 검사한다.
use super::*;
use crate::domain::composition::{Draft, Layout, Mark, Plan, Tool, MAX_MARKS};
use ::image::{imageops, Rgba, RgbaImage};
use iced::{keyboard::key::Named, widget::image::Handle};

#[derive(Clone, Copy)]
pub(super) enum Command {
    Open,
    Single(usize),
    Layout(Layout),
    Tool(Tool),
    Move(Point),
    Down,
    Up,
    Exit,
    Step(i8, i8),
    SetPoint,
    Cancel,
    Undo,
    Redo,
    Apply,
}

pub(super) fn shortcut(key: &keyboard::Key, modifiers: keyboard::Modifiers) -> Option<Command> {
    use keyboard::Key;
    use Command::*;
    let step = if modifiers.shift() { 10 } else { 1 };
    Some(match key.as_ref() {
        Key::Character("z" | "Z") if modifiers.command() && modifiers.shift() => Redo,
        Key::Character("z" | "Z") if modifiers.command() => Undo,
        Key::Character("y" | "Y") if modifiers.command() => Redo,
        Key::Named(Named::Enter) if modifiers.command() => Apply,
        Key::Named(Named::Escape) => Cancel,
        Key::Named(Named::ArrowUp) => Step(0, -step),
        Key::Named(Named::ArrowDown) => Step(0, step),
        Key::Named(Named::ArrowLeft) => Step(-step, 0),
        Key::Named(Named::ArrowRight) => Step(step, 0),
        Key::Named(Named::Enter) => SetPoint,
        Key::Character(s) if !modifiers.command() && !modifiers.alt() => match s {
            "1" | "2" | "3" | "4" | "5" => Single((s.as_bytes()[0] - b'1') as usize),
            "m" | "M" => Tool(crate::domain::composition::Tool::Mask),
            "a" | "A" => Tool(crate::domain::composition::Tool::Arrow),
            "h" | "H" => Layout(crate::domain::composition::Layout::Horizontal),
            "v" | "V" => Layout(crate::domain::composition::Layout::Vertical),
            _ => return None,
        },
        _ => return None,
    })
}

pub(super) fn error(code: Code) -> &'static str {
    match code {
        Code::CompositionTooLarge => "이미지가 너무 큽니다. 다른 배치를 선택하세요.",
        Code::StaleJob => "편집 중인 이미지의 보관 시간이 지났습니다.",
        Code::InvalidSelection => "가릴 부분을 선택하거나 화살표를 그리세요.",
        _ => "편집 내용을 적용하지 못했습니다. 다시 시도하세요.",
    }
}

pub(super) struct Editor {
    draft: Draft,
    pub index: usize,
    pub tool: Tool,
    pub size: (u32, u32),
    base: RgbaImage,
    pub handle: Handle,
    redo: Vec<Mark>,
    point: Point,
    first: Option<Point>,
    pressed: bool,
    keyboard: bool,
}

impl Editor {
    fn new(book: &Library, job: &Job, layout: Layout, index: usize) -> Result<Self, Code> {
        let selected = job.photos.get(index).ok_or(Code::InvalidSelection)?;
        let photo_ids = if layout == Layout::Single {
            vec![selected.id.clone()]
        } else {
            job.photos.iter().map(|photo| photo.id.clone()).collect()
        };
        let draft = || Draft {
            job_id: job.id.clone(),
            revision: job.revision,
            layout,
            photo_ids: photo_ids.clone(),
            marks: vec![],
        };
        let plan = Plan::preview(job, draft())?;
        let scale = (300.0 / plan.width as f64).min(146.0 / plan.height as f64);
        let scaled = |n: u32| (n as f64 * scale).round() as u32;
        let (w, h) = (scaled(plan.width).max(1), scaled(plan.height).max(1));
        let mut base = RgbaImage::from_pixel(w, h, Rgba([255; 4]));
        let now = Instant::now();
        for part in &plan.parts {
            let (files, i) = book.thumbnail(&job.id, &job.photos[part.index].id, now)?;
            let image = ::image::load_from_memory(&files.thumbnail(i)?).map_err(|_| Code::FileUnavailable)?;
            let (x, y) = (scaled(part.x), scaled(part.y));
            let tile = imageops::resize(
                &image,
                (scaled(part.x + part.width) - x).max(1),
                (scaled(part.y + part.height) - y).max(1),
                imageops::FilterType::Triangle,
            );
            imageops::replace(&mut base, &tile, i64::from(x), i64::from(y));
        }
        Ok(Self {
            draft: draft(),
            index,
            tool: Tool::Mask,
            size: (plan.width, plan.height),
            handle: Handle::from_rgba(w, h, base.clone().into_raw()),
            base,
            redo: vec![],
            point: Point::new(w as f32 / 2., h as f32 / 2.),
            first: None,
            pressed: false,
            keyboard: false,
        })
    }

    pub(super) fn matches(&self, job: Option<&Job>) -> bool {
        job.is_some_and(|job| {
            job.id == self.draft.job_id && job.revision == self.draft.revision && job.result.is_none()
        })
    }

    pub fn layout(&self) -> Layout {
        self.draft.layout
    }
    pub fn hint(&self) -> &'static str {
        if self.keyboard {
            return "방향키로 이동하고 Enter를 눌러 위치를 정하세요.";
        }
        match self.tool {
            Tool::Mask => "가릴 부분을 드래그하세요.",
            Tool::Arrow => "화살표를 그릴 방향으로 드래그하세요.",
        }
    }
    pub fn count(&self) -> usize {
        self.draft.marks.len()
    }
    pub fn bounds(&self) -> (u32, u32) {
        self.base.dimensions()
    }

    fn mark(&self) -> Option<Mark> {
        let a = self.first?;
        let b = self.point;
        let (w, h) = self.bounds();
        let coord = |a: f32, b: f32, view: u32, real: u32| {
            let scale = |p: f32| (p as f64 / view as f64).clamp(0., 1.) * real as f64;
            if self.tool == Tool::Mask {
                (scale(a.min(b)).floor() as u32, scale(a.max(b)).ceil() as u32)
            } else {
                (scale(a).round() as u32, scale(b).round() as u32)
            }
        };
        let (x1, x2) = coord(a.x, b.x, w, self.size.0);
        let (y1, y2) = coord(a.y, b.y, h, self.size.1);
        let valid = match self.tool {
            Tool::Mask => a.x != b.x && a.y != b.y && x1 != x2 && y1 != y2,
            Tool::Arrow => x1.abs_diff(x2).max(y1.abs_diff(y2)) >= 2,
        };
        valid.then_some(Mark { kind: self.tool, x1, y1, x2, y2 })
    }

    fn paint(&mut self) {
        let (w, h) = self.bounds();
        let x = |v: u32| (v * w + self.size.0 / 2) / self.size.0;
        let y = |v: u32| (v * h + self.size.1 / 2) / self.size.1;
        let marks: Vec<_> = self
            .draft
            .marks
            .iter()
            .copied()
            .chain(self.mark())
            .map(|m| Mark { kind: m.kind, x1: x(m.x1), y1: y(m.y1), x2: x(m.x2), y2: y(m.y2) })
            .collect();
        let mut pixels = self.base.clone();
        crate::storage::composition::draw_marks(&mut pixels, &marks);
        if self.keyboard {
            let (x, y) = ((self.point.x as u32).min(w - 1), (self.point.y as u32).min(h - 1));
            let ink = Rgba([0, 171, 221, 255]);
            for i in x.saturating_sub(4)..=(x + 4).min(w - 1) {
                pixels.put_pixel(i, y, ink);
            }
            for i in y.saturating_sub(4)..=(y + 4).min(h - 1) {
                pixels.put_pixel(x, i, ink);
            }
        }
        self.handle = Handle::from_rgba(w, h, pixels.into_raw());
    }

    pub fn cancel_mark(&mut self) {
        self.pressed = false;
        self.first = None;
        self.keyboard = false;
        self.paint();
    }

    fn finish(&mut self) {
        if let Some(mark) = self.mark() {
            self.draft.marks.push(mark);
            self.redo.clear();
            self.first = None;
        }
    }

    fn input(&mut self, command: Command) -> &'static str {
        use Command::*;
        match command {
            Move(point) => {
                self.point = point;
                if self.first.is_none() && !self.keyboard {
                    return "";
                }
                self.keyboard = false;
            }
            Down | SetPoint if self.count() >= MAX_MARKS => {
                return "가리기와 화살표는 합쳐서 32개까지 추가할 수 있습니다."
            }
            Down => {
                self.pressed = true;
                self.first.get_or_insert(self.point);
            }
            Up if self.pressed => {
                self.pressed = false;
                self.finish();
            }
            Exit if self.pressed => self.cancel_mark(),
            SetPoint => {
                self.keyboard = true;
                if self.first.is_none() {
                    self.first = Some(self.point);
                } else {
                    self.finish();
                }
            }
            Step(dx, dy) => {
                self.keyboard = true;
                let (w, h) = self.bounds();
                self.point.x = (self.point.x + dx as f32).clamp(0., w as f32);
                self.point.y = (self.point.y + dy as f32).clamp(0., h as f32);
            }
            Tool(tool) => {
                self.cancel_mark();
                self.tool = tool;
            }
            Cancel => self.cancel_mark(),
            Undo if self.first.is_some() => self.cancel_mark(),
            Undo => {
                if let Some(mark) = self.draft.marks.pop() {
                    self.redo.push(mark);
                }
            }
            Redo if self.first.is_none() => {
                if let Some(mark) = self.redo.pop() {
                    self.draft.marks.push(mark);
                }
            }
            _ => return "",
        }
        self.paint();
        if self.first.is_some() {
            "끝점을 선택하세요. Esc를 누르면 취소됩니다."
        } else {
            "편집한 뒤에도 원본으로 되돌릴 수 있습니다."
        }
    }
}

impl Trial {
    pub(super) fn edit(&mut self, command: Command) -> Task<Message> {
        if self.fixtures || self.work.is_some() || self.book.idle().is_err() {
            return Task::none();
        }
        let Some(job) = &self.job else {
            return Task::none();
        };
        let target = match command {
            Command::Open if self.page == Page::Main && job.result.is_none() => Some((Layout::Single, 0)),
            _ if self.page != Page::Editor || !self.editor.as_ref().is_some_and(|e| e.matches(Some(job))) => {
                return Task::none()
            }
            Command::Single(i) if i < job.photos.len() => Some((Layout::Single, i)),
            Command::Layout(layout) if job.photos.len() > 1 => Some((layout, 0)),
            _ => None,
        };
        if let Some((layout, i)) = target {
            if self.editor.as_ref().is_some_and(|e| e.layout() == layout && e.index == i) {
                return Task::none();
            }
            match Editor::new(&self.book, job, layout, i) {
                Ok(editor) => {
                    self.editor = Some(editor);
                    self.status = if job.photos.len() > 1 {
                        "이미지나 방향을 바꾸면 그린 내용이 지워집니다."
                    } else {
                        "편집한 뒤에도 원본으로 되돌릴 수 있습니다."
                    };
                    return self.show(Page::Editor);
                }
                Err(code) => self.status = error(code),
            }
        } else if let Some(editor) = &mut self.editor {
            match command {
                Command::Cancel if editor.first.is_none() => return self.control(Control::Page(Page::Main)),
                Command::Apply if editor.first.is_some() => {
                    self.status = "끝점을 선택하거나 Esc를 눌러 취소하세요."
                }
                Command::Apply => {
                    let draft = Draft {
                        job_id: job.id.clone(),
                        revision: job.revision,
                        layout: editor.layout(),
                        photo_ids: editor.draft.photo_ids.clone(),
                        marks: editor.draft.marks.clone(),
                    };
                    return self.compose(draft);
                }
                _ => {
                    let status = editor.input(command);
                    if !status.is_empty() {
                        self.status = status;
                    }
                }
            }
        }
        Task::none()
    }
}
