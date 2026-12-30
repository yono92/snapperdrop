mod style;
use super::{tray, Action, Control, Message, Page, Size, Target, Trial, LIMIT};
use iced::{
    border, mouse,
    widget::{
        button, column, container, image, mouse_area, opaque, row, stack, text, tooltip, Column, Row, Space,
    },
    window, Alignment, Element, Fill,
};
use std::sync::LazyLock;
use style::*;

struct Logo {
    handle: image::Handle,
    icon: Option<window::Icon>,
}

// PNG 핸들을 뷰마다 만들면 Iced가 매번 새 이미지로 보고 비동기로 다시 읽는다.
// 고정 로고만 한 번 디코딩하고, 첫 프레임부터 같은 RGBA 핸들을 사용한다.
static LOGO: LazyLock<Logo> = LazyLock::new(|| {
    let pixels = ::image::load_from_memory(include_bytes!("../../icons/128x128.png"))
        .expect("내장 SnapperDrop 로고 PNG")
        .into_rgba8();
    let (width, height) = pixels.dimensions();
    let rgba = pixels.into_raw();
    Logo {
        icon: window::icon::from_rgba(rgba.clone(), width, height).ok(),
        handle: image::Handle::from_rgba(width, height, rgba),
    }
});

fn logo(size: f32) -> image::Image {
    image(&LOGO.handle).width(size).height(size)
}

pub(super) fn corner(size: Size, work: Size) -> iced::Point {
    iced::Point::new((work.width - size.width - 12.).max(0.), (work.height - size.height - 12.).max(0.))
}

pub(super) fn settings(count: usize) -> window::Settings {
    let height = match count {
        0 => 94.,
        1 => 210.,
        2 | 3 => 218.,
        _ => 304.,
    };
    window::Settings {
        size: Size::new(324., height),
        position: window::Position::SpecificWith(anchor),
        decorations: false,
        level: window::Level::AlwaysOnTop,
        resizable: false,
        exit_on_close_request: false,
        icon: LOGO.icon.clone(),
        #[cfg(windows)]
        platform_specific: window::settings::PlatformSpecific {
            drag_and_drop: false,
            undecorated_shadow: true,
            corner_preference: window::settings::platform::CornerPreference::Round,
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(super) fn anchor(size: Size, screen: Size) -> iced::Point {
    #[cfg(windows)]
    let screen = crate::platform::native::primary_work_size(screen);
    corner(size, screen)
}

const WIDTH: f32 = 360.;
const PAD: f32 = 12.;
const INNER: f32 = WIDTH - 2. * PAD;
const BAR: f32 = 52.;

fn preview_height(state: &Trial) -> f32 {
    // 창 크기에만 상한을 둔다. 사진은 Contain으로 전부 표시한다.
    let Some(photo) = state.job.as_ref().and_then(|job| job.photos.first()) else { return 190. };
    (INNER * photo.height_px as f32 / photo.width_px.max(1) as f32).round().clamp(112., 270.)
}

fn tile_height(count: usize) -> f32 {
    if count == 2 {
        98.
    } else {
        68.
    }
}

fn main_height(state: &Trial) -> f32 {
    let count = state.thumbnails.len();
    let middle = match count {
        0 => 74.,
        1 => preview_height(state),
        _ => (tile_height(count) + 32. + 8.) * count.div_ceil(3) as f32 + 34.,
    };
    BAR * 2. + middle
}

pub(super) fn layout(state: &Trial) -> window::Settings {
    let mut settings = settings(state.thumbnails.len());
    if !state.fixtures {
        let height = match state.page {
            Page::Settings => 282.,
            Page::History => 144. + 43. * state.jobs.len().max(1) as f32,
            Page::Folded => 56.,
            Page::Editor => 432.,
            Page::Reveal | Page::Forget => 215.,
            Page::Main => main_height(state),
        };
        settings.size = Size::new(if state.page == Page::Folded { 226. } else { WIDTH }, height);
    }
    settings
}

pub(super) fn surface(theme: &iced::Theme) -> iced::theme::Style {
    let p = palette(theme);
    iced::theme::Style { background_color: p.paper, text_color: p.ink }
}

fn control<'a>(
    state: &Trial,
    content: impl Into<Element<'a, Message>>,
    intent: Control,
    kind: Kind,
) -> button::Button<'a, Message> {
    let message = Message::Control(state.card.key, state.seq, intent);
    button(content)
        .on_press_maybe((state.work.is_none() && state.card.active.is_none()).then_some(message))
        .style(paint(kind))
}

fn action<'a>(
    state: &Trial,
    label: impl Into<String>,
    intent: Control,
    primary: bool,
) -> button::Button<'a, Message> {
    let kind = if primary { Kind::Accent } else { Kind::Soft };
    control(state, text(label.into()).size(13).center().width(Fill), intent, kind).padding([7, 6])
}

fn hint<'a>(content: impl Into<Element<'a, Message>>, label: &'static str) -> Element<'a, Message> {
    tooltip(content, text(label).size(12), tooltip::Position::Bottom)
        .padding(6)
        .gap(4)
        .delay(std::time::Duration::from_millis(450))
        .style(panel)
        .into()
}

fn close(state: &Trial) -> Element<'_, Message> {
    hint(
        button(container(symbol(CLOSE, 14.)).center(30))
            .padding(0)
            .style(paint(Kind::Close))
            .on_press(Message::Close(state.card.key.id)),
        "닫기 · Esc",
    )
}

fn header(state: &Trial) -> Element<'_, Message> {
    let mut title = row![logo(28.)].spacing(8).align_y(Alignment::Center).width(Fill);
    if state.page == Page::Main && !state.status.is_empty() && state.job.is_some() && !state.fixtures {
        title = title.push(text(state.status).size(11.5).width(Fill));
    } else {
        title = title.push(text("SnapperDrop").font(BRAND).size(15));
    }
    if state.fixtures {
        title = title.push(text("드래그 시험").size(11).style(subtle));
    }
    let mut head = row![mouse_area(container(title).center_y(34).width(Fill))
        .interaction(mouse::Interaction::Move)
        .on_press(Message::MoveCard(state.card.key))]
    .spacing(2)
    .align_y(Alignment::Center);
    if !state.fixtures {
        if state.page == Page::Main {
            let icon = |glyph, intent| {
                control(state, container(symbol(glyph, 16.)).center(30), intent, Kind::Plain).padding(0)
            };
            head = head
                .push(hint(icon(HISTORY, Control::Page(Page::History)), "최근 캡처 · R"))
                .push(hint(icon(MORE, Control::Menu(!state.menu_open)), "더보기"));
        } else {
            let back = if state.page == Page::Editor { "편집 취소" } else { "뒤로" };
            head = head.push(control(
                state,
                row![symbol(BACK, 13.), text(back).size(12)].spacing(5).align_y(Alignment::Center),
                Control::Page(Page::Main),
                Kind::Plain,
            ));
        }
    }
    container(head.push(close(state))).center_y(if state.fixtures { 36. } else { BAR }).width(Fill).into()
}

fn drag<'a>(state: &Trial, view: impl Into<Element<'a, Message>>, target: Target) -> Element<'a, Message> {
    mouse_area(view)
        .interaction(mouse::Interaction::Grab)
        .on_press(Message::Press(state.card.key, state.seq, target))
        .into()
}

fn preview(state: &Trial, i: usize, width: f32, height: f32) -> Element<'_, Message> {
    let img = image(state.thumbnails[i].clone())
        .width(width)
        .height(height)
        .content_fit(iced::ContentFit::Contain)
        .border_radius(8);
    drag(state, container(img).width(width).height(height).style(panel), Target::Photo(i))
}

fn photos(state: &Trial) -> Column<'_, Message> {
    let count = state.thumbnails.len();
    if count == 1 && !state.fixtures {
        return column![preview(state, 0, INNER, preview_height(state))];
    }
    let usable = if state.fixtures { 300. } else { INNER };
    let cols = count.clamp(1, 3) as f32;
    let width = (usable + 8.) / cols - 8.;
    let height = if state.fixtures {
        if count == 1 {
            88.
        } else {
            50.
        }
    } else {
        tile_height(count)
    };
    let mut grid = Column::new().spacing(8);
    for (line, group) in state.thumbnails.chunks(3).enumerate() {
        let mut strip = Row::new().spacing(8);
        for offset in 0..group.len() {
            let i = line * 3 + offset;
            let mut cell = column![preview(state, i, width, height)].width(width);
            if !state.fixtures {
                let small =
                    |name, intent| control(state, text(name).size(12), intent, Kind::Plain).padding([4, 5]);
                let controls = row![
                    text((i + 1).to_string()).size(11).style(subtle),
                    Space::new().width(Fill),
                    small("복사", Control::Copy(i)),
                    small("빼기", Control::Remove(i))
                ]
                .align_y(Alignment::Center);
                cell = cell.push(container(controls).center_y(32));
            }
            strip = strip.push(cell);
        }
        grid = grid.push(strip);
    }
    if count >= 2 {
        let all = container(
            row![logo(21.), text(format!("{}장 모두 끌기", count)).size(13).font(BOLD),]
                .spacing(7)
                .align_y(Alignment::Center),
        )
        .center_x(Fill)
        .center_y(34)
        .style(panel);
        grid = grid.push(drag(state, all, Target::Bundle));
    }
    grid
}

fn toolbar(state: &Trial) -> Element<'_, Message> {
    let count = state.thumbnails.len();
    let item = |icon, label, intent, kind| {
        let content =
            row![symbol(icon, 16.), text(label).size(13).font(BOLD)].spacing(6).align_y(Alignment::Center);
        control(state, container(content).center_y(30), intent, kind).padding([0, 9])
    };
    let mut actions = Row::new().align_y(Alignment::Center).spacing(3);
    if count == 1 {
        actions = actions.push(item(COPY, "복사", Control::Copy(0), Kind::Plain));
    }
    if state.job.as_ref().is_some_and(|j| j.result.is_some()) {
        actions = actions.push(Space::new().width(Fill)).push(item(
            BACK,
            "원본으로 되돌리기",
            Control::Page(Page::Reveal),
            Kind::Soft,
        ));
    } else if count > 0 {
        let label = if count == 1 { "편집" } else { "편집 및 합치기" };
        actions = actions
            .push(item(EDIT, label, Control::Edit(super::editor::Command::Open), Kind::Plain))
            .push(Space::new().width(Fill));
        if count < LIMIT {
            actions = actions.push(item(ADD, "한 장 더", Control::Capture(true), Kind::Accent));
        } else {
            actions = actions.push(text("5장 가득 참").size(12).style(subtle));
        }
    } else {
        actions = actions.push(Space::new().width(Fill)).push(item(
            CAPTURE,
            "새 캡처",
            Control::Capture(false),
            Kind::Accent,
        ));
    }
    container(actions).width(Fill).center_y(BAR).into()
}

fn main_card(state: &Trial) -> Element<'_, Message> {
    let content: Element<'_, Message> = if state.thumbnails.is_empty() {
        let label =
            if state.status.is_empty() { "캡처할 화면을 선택하세요." } else { state.status };
        let keys = match state.keys {
            [Some(a), Some(b)] => format!("캡처 {a}    ·    최근 {b}"),
            _ => "사용할 수 없는 단축키가 있습니다. 설정에서 확인하세요.".to_owned(),
        };
        container(
            column![text(label).size(13), text(keys).size(11.5).style(subtle)]
                .spacing(5)
                .align_x(Alignment::Center),
        )
        .center_x(Fill)
        .center_y(74)
        .style(panel)
        .into()
    } else {
        photos(state).into()
    };
    let base = column![header(state), content, toolbar(state)].width(Fill);
    if !state.menu_open {
        return base.into();
    }
    let entry = |icon, label, intent, kind| {
        let line = row![symbol(icon, 14.), text(label).size(13)].spacing(9).align_y(Alignment::Center);
        control(state, line, intent, kind).padding([8, 10]).width(Fill)
    };
    let mut entries = column![
        entry(CAPTURE, "새 캡처", Control::Capture(false), Kind::Plain),
        entry(SETTINGS, "설정", Control::Page(Page::Settings), Kind::Plain)
    ];
    if state.job.is_some() {
        entries = entries.push(entry(TRASH, "기록 삭제", Control::Page(Page::Forget), Kind::Danger));
    }
    let popup = container(entries).padding(4).width(152).style(|theme: &iced::Theme| {
        let p = palette(theme);
        container::Style::default()
            .background(p.paper)
            .border(border::rounded(10).width(1).color(p.line))
            .shadow(iced::Shadow {
                color: iced::Color::BLACK.scale_alpha(0.18),
                offset: iced::Vector::new(0., 4.),
                blur_radius: 16.,
            })
    });
    let dismiss = mouse_area(Space::new().width(Fill).height(Fill)).on_press(Message::Control(
        state.card.key,
        state.seq,
        Control::Menu(false),
    ));
    stack![
        base,
        opaque(dismiss),
        container(opaque(popup)).align_right(Fill).padding(iced::Padding {
            top: 44.,
            right: 26.,
            ..Default::default()
        })
    ]
    .into()
}

fn content(state: &Trial) -> Column<'_, Message> {
    let count = state.thumbnails.len();
    let mut body = column![header(state)].spacing(8);
    match state.page {
        Page::Editor => {
            use super::editor::Command as Edit;
            use crate::domain::composition::{Layout, Tool};
            let Some(editor) = &state.editor else { return body };
            let key = state.card.key;
            let seq = state.seq;
            let button = |label: &str, command, selected| {
                action(state, label, Control::Edit(command), selected).width(Fill)
            };
            if count >= 2 {
                let mut choices = Row::new().spacing(4);
                for i in 0..count {
                    choices = choices.push(button(
                        &format!("{}", i + 1),
                        Edit::Single(i),
                        editor.layout() == Layout::Single && editor.index == i,
                    ));
                }
                for (label, layout) in [("가로", Layout::Horizontal), ("세로", Layout::Vertical)] {
                    choices = choices
                        .push(button(label, Edit::Layout(layout), editor.layout() == layout).width(60));
                }
                body = body.push(choices.align_y(Alignment::Center));
            } else {
                body = body.push(text("이미지 편집").size(15));
            }
            let (w, h) = editor.bounds();
            let canvas = mouse_area(image(editor.handle.clone()).width(w as f32).height(h as f32))
                .interaction(mouse::Interaction::Crosshair)
                .on_move(move |p| Message::Control(key, seq, Control::Edit(Edit::Move(p))))
                .on_press(Message::Control(key, seq, Control::Edit(Edit::Down)))
                .on_release(Message::Control(key, seq, Control::Edit(Edit::Up)))
                .on_exit(Message::Control(key, seq, Control::Edit(Edit::Exit)));
            body = body
                .push(container(canvas).center_x(Fill).center_y(146).style(panel))
                .push(
                    row![
                        button("가리기", Edit::Tool(Tool::Mask), editor.tool == Tool::Mask),
                        button("화살표", Edit::Tool(Tool::Arrow), editor.tool == Tool::Arrow),
                        button("실행 취소", Edit::Undo, false),
                        button("다시 실행", Edit::Redo, false)
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .push(
                    text(format!(
                        "{} × {} px    ·    표시 {} / 32",
                        editor.size.0,
                        editor.size.1,
                        editor.count()
                    ))
                    .size(12),
                )
                .push(text(editor.hint()).size(12).style(subtle))
                .push(button(
                    match editor.layout() {
                        Layout::Single => "편집 적용",
                        Layout::Horizontal => "가로로 합치기",
                        Layout::Vertical => "세로로 합치기",
                    },
                    Edit::Apply,
                    true,
                ));
        }
        Page::Reveal | Page::Forget => {
            let reveal = state.page == Page::Reveal;
            let (title, description, label, intent) = if reveal {
                (
                    "원본으로 되돌릴까요?",
                    "편집 내용이 사라지고 가렸던 부분이 다시 보입니다. 이후에는 원본을 복사하거나 드래그할 수 있습니다.",
                    "원본으로 되돌리기",
                    Control::ConfirmReveal,
                )
            } else {
                let message = if state.job.as_ref().is_some_and(|job| job.result.is_some()) {
                    "원본과 편집한 이미지를 모두 지웁니다. 따로 저장한 파일은 그대로 남습니다."
                } else if count > 1 {
                    "이 묶음의 이미지를 모두 지웁니다. 따로 저장한 파일은 그대로 남습니다."
                } else {
                    "이 이미지를 목록에서 지웁니다. 따로 저장한 파일은 그대로 남습니다."
                };
                ("최근 캡처에서 삭제할까요?", message, "삭제", Control::Forget)
            };
            body = body.push(text(title).size(16)).push(text(description).size(13).style(subtle)).push(
                row![
                    action(state, "취소", Control::Page(Page::Main), true).width(Fill),
                    action(state, label, intent, false).width(Fill)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            return body;
        }
        Page::Settings => {
            body = body.push(
                text(if state.tray {
                    "작업 표시줄에서 SnapperDrop 아이콘을 눌러 메뉴를 여세요."
                } else {
                    "트레이 아이콘이 보이지 않으면 앱을 다시 실행하세요."
                })
                .size(12)
                .style(subtle),
            );
            for (index, title, kind, fallback) in
                [(0, "새 캡처", Action::Capture, "F7"), (1, "최근 캡처 열기", Action::Recent, "F8")]
            {
                let mut item =
                    row![text(title).size(13), Space::new().width(Fill)].align_y(Alignment::Center);
                if let Some(key) = state.keys[index] {
                    item = item.push(text(key).size(13));
                } else if state.retry[index] {
                    item = item.push(text("사용할 수 없음").size(13).style(subtle));
                } else {
                    item = item.push(
                        action(state, format!("Ctrl+Shift+{fallback} 사용"), Control::Retry(kind), false)
                            .width(155),
                    );
                }
                body = body.push(container(item).center_y(30));
            }
            body = body
                .push(
                    text(if state.reachable() {
                        "×를 누르면 창만 닫히고 앱은 계속 실행됩니다."
                    } else {
                        "창을 닫으려면 먼저 최근 캡처 단축키를 설정하세요."
                    })
                    .size(12)
                    .style(subtle),
                )
                .push(action(state, "SnapperDrop 종료", Control::Quit, false).width(Fill));
            return body;
        }
        Page::History => {
            body = body.push(text("최근 10분 동안 캡처한 이미지").size(13).style(subtle));
            if state.jobs.is_empty() {
                return body.push(text("최근 캡처가 없습니다.").size(14));
            }
            for (i, job) in state.jobs.iter().enumerate() {
                let label = format!(
                    "{}   ·   {}장   ·   {} × {} px{}",
                    if i == 0 { "1  (최신)".to_string() } else { (i + 1).to_string() },
                    job.photos.len(),
                    job.photos[0].width_px,
                    job.photos[0].height_px,
                    if job.result.is_some() { "   ·   편집 결과" } else { "" }
                );
                body = body.push(action(state, label, Control::Select(job.id.clone()), false).width(Fill));
            }
            return body.push(text("숫자 키로도 항목을 선택할 수 있습니다.").size(12).style(subtle));
        }
        Page::Main => return column![header(state), photos(state)].spacing(5),
        Page::Folded => {
            return column![container(
                row![
                    logo(26.),
                    action(state, format!("{}장 펼치기", count), Control::Page(Page::Main), true).width(Fill),
                    close(state),
                ]
                .spacing(6)
                .align_y(Alignment::Center)
            )
            .center_y(Fill)];
        }
    }
    if !state.status.is_empty() {
        body = body.push(text(state.status).size(12).style(subtle));
    }
    body
}

fn frame(theme: &iced::Theme) -> container::Style {
    let p = palette(theme);
    container::Style::default().background(p.paper).border(border::rounded(8).color(p.line).width(1))
}

fn tray_menu(state: &Trial, menu: &tray::Popup) -> Element<'static, Message> {
    use tray::Item;
    let header =
        row![logo(26.), text("SnapperDrop").font(BRAND).size(15)].spacing(8).align_y(Alignment::Center);
    let divider = || {
        container(
            container(Space::new())
                .width(Fill)
                .height(1)
                .style(|theme| container::Style::default().background(palette(theme).line)),
        )
        .padding([6, 6])
    };
    let entry = |item, glyph, label: &'static str, hint: Option<&'static str>| {
        let mut content = row![symbol(glyph, 16.), text(label).size(13.5), Space::new().width(Fill)]
            .spacing(10)
            .align_y(Alignment::Center);
        if let Some(key) = hint {
            content = content.push(text(key).font(iced::Font::with_name("Segoe UI")).size(12).style(subtle));
        }
        let selected = menu.selected() == Some(item);
        let kind = if item == Item::Quit { Kind::Danger } else { Kind::Plain };
        button(container(content).width(Fill).center_y(36))
            .padding([0, 10])
            .style(move |theme, status| {
                let active = selected || matches!(status, button::Status::Hovered | button::Status::Pressed);
                if active && item == Item::Capture {
                    paint(Kind::Accent)(theme, button::Status::Active)
                } else {
                    paint(kind)(theme, if selected { button::Status::Hovered } else { status })
                }
            })
            .on_press(Message::TrayAction(menu.id, item))
    };
    let shortcut = |i: usize| Some(state.keys[i].unwrap_or("미등록"));
    container(column![
        container(header).padding([0, 6]).center_y(40),
        divider(),
        entry(Item::Capture, CAPTURE, "새 캡처", shortcut(0)),
        entry(Item::Recent, HISTORY, "최근 캡처", shortcut(1)),
        divider(),
        entry(Item::Settings, SETTINGS, "설정", None),
        entry(Item::Quit, '\u{e7e8}', "종료", None),
    ])
    .padding(iced::Padding { top: 6., ..iced::Padding::new(8.) })
    .width(Fill)
    .height(Fill)
    .style(frame)
    .into()
}

pub(super) fn view(state: &Trial, id: window::Id) -> Element<'_, Message> {
    if let Some(menu) = state.popup.as_ref().filter(|menu| menu.id == id) {
        return tray_menu(state, menu);
    }
    if id != state.card.key.id {
        return Space::new().into();
    }
    let body =
        if state.page == Page::Main && !state.fixtures { main_card(state) } else { content(state).into() };
    container(body).padding([0, PAD as u16]).width(Fill).height(Fill).style(frame).into()
}
