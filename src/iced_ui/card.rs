#[cfg(windows)]
mod integration;
mod style;
mod ai;
mod video;
mod support;
use super::{tray, Binding, Control, Locale, Message, Page, Preferences, Size, Target, Trial, LIMIT};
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
        #[cfg(target_os = "linux")]
        platform_specific: window::settings::PlatformSpecific {
            application_id: "io.github.yono92.SnapperDrop".into(),
            ..Default::default()
        },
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
            #[cfg(windows)]
            Page::Integration => 516.,
            Page::Support(_) => 532.,
            Page::Settings if state.updater.portable => 635.,
            Page::Settings => 560.,
            Page::Ai => 466.,
            Page::AiRequest if state.mcp.as_ref().is_some_and(|p| {
                matches!(p.stage, super::ai::Stage::Ask)
            }) => 280.,
            Page::AiRequest => 426.,
            Page::Video => if let Some(session)=&state.video.session{
                if session.stage()==crate::storage::video::Stage::Ready{
                    #[cfg(target_os = "linux")]
                    let extra=if session.options.crop.is_some(){30.}else{0.};
                    #[cfg(not(target_os = "linux"))]
                    let extra=0.;
                    226.+extra+if cfg!(target_os="macos")&&session.options.system{74.}else{0.}
                }else{192.}
            }
                else if state.video.setup||state.video.movie.is_none(){
                    let selected=state.video.system||state.video.mic;
                    let effects=state.video.clicks || state.video.cursor || state.video.navigation;
                    #[cfg(target_os = "linux")]
                    let extra=if state.video.crop.is_some(){180.}else if state.video.navigation{52.}else{0.};
                    #[cfg(not(target_os = "linux"))]
                    let extra=0.;
                    576.+extra+if selected{86.}else{0.}+if effects{136.}else{0.}
                        +if state.video.effects && effects{250.}else{0.}
                        +if state.status.is_empty(){0.}else{40.}
                }else{492.},
            Page::Tools => 512.,
            Page::History => 158. + 43. * state.jobs.len().max(1) as f32,
            #[cfg(target_os = "linux")]
            Page::Pick(_) if super::native::wayland() => 302.,
            #[cfg(unix)]
            Page::Pick(_) => 244.,
            Page::Folded => 56.,
            Page::Editor => 432.,
            Page::Reveal | Page::Forget | Page::Clear => 215.,
            Page::Main => main_height(state),
        };
        settings.size = Size::new(if state.page == Page::Folded { 262. } else { WIDTH }, height);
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
        state.lang.close(),
    )
}

fn open_settings(state: &Trial) -> Element<'_, Message> {
    #[cfg(windows)]
    let highlight = state.windows.focus == Some(super::integration::Intent::Open);
    #[cfg(not(windows))]
    let highlight = false;
    let update = state.updater.available();
    hint(
        control(
            state,
            container(symbol(SETTINGS, 16.)).center(30),
            Control::Page(Page::Settings),
            if highlight || update { Kind::Accent } else { Kind::Plain },
        )
        .padding(0),
        if update { state.lang.update_badge() } else { state.lang.settings() },
    )
}

fn header(state: &Trial) -> Element<'_, Message> {
    let mut title = row![logo(28.)].spacing(8).align_y(Alignment::Center).width(Fill);
    if state.page == Page::Main && !state.status.is_empty() && state.job.is_some() && !state.fixtures {
        title = title.push(text(state.status).size(11.5).width(Fill));
    } else if state.page == Page::Main && state.updater.available() && !state.fixtures {
        title = title.push(text(state.lang.update_badge()).size(13).width(Fill));
    } else {
        title = title.push(text("SnapperDrop").font(BRAND).size(15));
    }
    if state.fixtures {
        title = title.push(text(state.lang.fixtures()).size(11).style(subtle));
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
                .push(open_settings(state))
                .push(hint(icon(HISTORY, Control::Page(Page::History)), state.lang.recent_hint()))
                .push(hint(icon(MORE, Control::Menu(!state.menu_open)), state.lang.more()));
        } else {
            let back = if state.page == Page::Editor { state.lang.cancel_edit() } else { state.lang.back() };
            #[cfg(windows)]
            if state.page == Page::Integration {
                return container(
                    head.push(
                        integration::choice(state, back, super::integration::Intent::Back, false).width(64),
                    )
                    .push(close(state)),
                )
                .center_y(BAR)
                .width(Fill)
                .into();
            }
            head = head.push(control(
                state,
                row![symbol(BACK, 13.), text(back).size(12)].spacing(5).align_y(Alignment::Center),
                state.back_action(),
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
                    |name, intent| control(state, text(name).size(11.5), intent, Kind::Plain).padding([4, 3]);
                let controls = row![
                    text((i + 1).to_string()).size(11).style(subtle),
                    Space::new().width(Fill),
                    small(state.lang.copy(), Control::Copy(i)),
                    small(state.lang.remove(), Control::Remove(i))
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
            row![logo(21.), text(state.lang.drag_all(count)).size(13).font(BOLD),]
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
        actions = actions.push(item(COPY, state.lang.copy(), Control::Copy(0), Kind::Plain));
    }
    if state.job.as_ref().is_some_and(|j| j.result.is_some()) {
        actions = actions.push(Space::new().width(Fill)).push(item(
            BACK,
            state.lang.restore(),
            Control::Page(Page::Reveal),
            Kind::Soft,
        ));
    } else if count > 0 {
        let label = if count == 1 { state.lang.edit() } else { state.lang.combine() };
        actions = actions
            .push(item(EDIT, label, Control::Edit(super::editor::Command::Open), Kind::Plain))
            .push(Space::new().width(Fill));
        if count < LIMIT {
            actions = actions.push(item(ADD, state.lang.add_capture(), Control::Capture(true), Kind::Accent));
        } else {
            actions = actions.push(text(state.lang.full()).size(12).style(subtle));
        }
    } else {
        actions = actions.push(item(EDIT,state.lang.video(),Control::Video(super::video::Intent::Open),Kind::Soft)).push(Space::new().width(Fill)).push(item(
            CAPTURE,
            state.lang.capture(),
            Control::Capture(false),
            Kind::Accent,
        ));
    }
    container(actions).width(Fill).center_y(BAR).into()
}

fn main_card(state: &Trial) -> Element<'_, Message> {
    let content: Element<'_, Message> = if state.thumbnails.is_empty() {
        let label = if state.status.is_empty() { state.lang.select_screen() } else { state.status };
        let keys = match state.keys {
            [true, true, ..] => {
                state.lang.keys(state.shortcut_label(Binding::Capture), state.shortcut_label(Binding::Recent))
            }
            _ if state.system_shortcuts() => state.lang.launcher().to_owned(),
            _ => state.lang.check_keys().to_owned(),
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
        entry(CAPTURE, state.lang.capture(), Control::Capture(false), Kind::Plain),
        entry(EDIT, state.lang.tools(), Control::Page(Page::Tools), Kind::Plain),
        entry(SETTINGS, state.lang.settings(), Control::Page(Page::Settings), Kind::Plain)
    ];
    if state.job.is_some() {
        entries = entries.push(entry(TRASH, state.lang.forget(), Control::Page(Page::Forget), Kind::Danger));
    }
    let popup = container(entries).padding(4).width(174).style(|theme: &iced::Theme| {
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
            top: 35.,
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
        Page::Support(section)=>return body.push(support::panel(state,section)),
        Page::Video => return body.push(video::panel(state)),
        Page::Ai => return body.push(ai::panel(state)),
        Page::AiRequest => return body.push(ai::review(state)),
        Page::Tools => {
            use super::tools::Action;
            let lang = state.lang;
            let item = |label, intent| action(state, label, Control::Tool(intent), false).width(Fill);
            body = body.push(text(lang.tools()).size(15).font(BOLD))
                .push(action(state,lang.video(),Control::Video(super::video::Intent::Open),true).width(Fill));
            if !state.status.is_empty() {
                body = body.push(text(state.status).size(12).style(subtle));
            }
            if state.tools.pin.is_some() {
                body = body.push(item(lang.unpin(),Action::Pin));
            } else if count > 0 {
                body = body.push(item(lang.pin_latest(),Action::Pin));
            }
            if count > 0 {
                body = body.push(item(lang.extract_text(),Action::Ocr));
            }
            if count > 1 {
                body = body.push(item(lang.scroll_join(),Action::Join));
            }
            #[cfg(windows)]
            let can_record = true;
            #[cfg(target_os = "linux")]
            let can_record = !super::native::wayland();
            #[cfg(any(windows,target_os = "linux"))]
            if can_record {
                body = body.push(text(lang.series_help()).size(12).style(subtle))
                    .push(row![item(lang.scroll_capture(),Action::Scroll),item(lang.record_gif(),Action::Record)].spacing(6));
            }
            let keep = if state.prefs.keep_captures { lang.keep_on() } else { lang.keep_off() };
            return body.push(text(lang.keep_warning()).size(12).style(subtle))
                .push(item(keep,Action::Keep))
                .push(item(lang.open_folder(),Action::Folder));
        }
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
                for (label, layout) in
                    [(state.lang.horizontal(), Layout::Horizontal), (state.lang.vertical(), Layout::Vertical)]
                {
                    choices = choices
                        .push(button(label, Edit::Layout(layout), editor.layout() == layout).width(60));
                }
                body = body.push(choices.align_y(Alignment::Center));
            } else {
                body = body.push(text(state.lang.edit_image()).size(15));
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
                        button(state.lang.mask(), Edit::Tool(Tool::Mask), editor.tool == Tool::Mask),
                        button(state.lang.arrow(), Edit::Tool(Tool::Arrow), editor.tool == Tool::Arrow),
                        button(state.lang.undo(), Edit::Undo, false),
                        button(state.lang.redo(), Edit::Redo, false)
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .push(text(state.lang.marks(editor.size.0, editor.size.1, editor.count())).size(12))
                .push(text(editor.hint(state.lang)).size(12).style(subtle))
                .push(button(
                    match editor.layout() {
                        Layout::Single => state.lang.apply(),
                        Layout::Horizontal => state.lang.join_h(),
                        Layout::Vertical => state.lang.join_v(),
                    },
                    Edit::Apply,
                    true,
                ));
        }
        Page::Reveal | Page::Forget | Page::Clear => {
            let reveal = state.page == Page::Reveal;
            let (title, description, label, intent) = if state.page == Page::Clear {
                (state.lang.clear_title(), state.lang.clear_body(), state.lang.clear_all(), Control::Clear)
            } else if reveal {
                (
                    state.lang.restore_title(),
                    state.lang.restore_body(),
                    state.lang.restore(),
                    Control::ConfirmReveal,
                )
            } else {
                let message = if state.job.as_ref().is_some_and(|job| job.result.is_some()) {
                    state.lang.delete_edited()
                } else if count > 1 {
                    state.lang.delete_bundle()
                } else {
                    state.lang.delete_one()
                };
                (state.lang.delete_title(), message, state.lang.delete(), Control::Forget)
            };
            body = body.push(text(title).size(16)).push(text(description).size(13).style(subtle)).push(
                row![
                    action(state, state.lang.cancel(), Control::Page(Page::Main), true).width(Fill),
                    action(state, label, intent, false).width(Fill)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
            return body;
        }
        #[cfg(windows)]
        Page::Integration => return body.push(integration::panel(state)),
        Page::Settings => {
            let l = state.lang;
            let lang = |name: &str, locale| {
                action(state, name, Control::Language(locale), state.prefs.locale == locale).width(Fill)
            };
            body = body
                .push(row![
                    text(l.language()).font(BOLD).size(13),
                    Space::new().width(Fill),
                    text(concat!("v", env!("CARGO_PKG_VERSION"))).size(11).style(subtle)
                ])
                .push(
                    row![
                        lang(l.system_label(), Locale::System),
                        lang("한국어", Locale::Korean),
                        lang("English", Locale::English)
                    ]
                    .spacing(5),
                )
                .push(text(l.shortcuts()).font(BOLD).size(13));
            for which in Binding::ALL {
                let title = match which {
                    Binding::Capture => l.capture(),
                    Binding::Recent => l.recent(),
                    Binding::Copy => l.copy_key(),
                    Binding::Video=>l.video_key(),
                    Binding::Pause=>l.video_pause_key(),
                };
                let recording = state.recording == Some(which);
                let key = state.prefs.get(which);
                let missing = key!=crate::preferences::Shortcut::NONE && which.index().is_some_and(|i| !state.keys[i]);
                let label = if recording {
                    l.record().to_string()
                } else if missing && !state.system_shortcuts() {
                    format!("!  {}", key.label())
                } else {
                    state.shortcut_label(which)
                };
                let reset = control(
                    state,
                    text(l.reset()).size(12).center().width(Fill),
                    Control::ResetKey(which),
                    Kind::Plain,
                )
                .on_press_maybe(
                    (state.binding.is_none()
                        && !(which.index().is_some() && state.system_shortcuts())
                        && (missing || key != Preferences::default().get(which)))
                    .then_some(Message::Control(state.card.key, state.seq, Control::ResetKey(which))),
                )
                .padding([6, 3])
                .width(54);
                body = body.push(
                    row![
                        text(title).size(13).width(Fill),
                        action(state, label, Control::Record(which), recording).width(164),
                        reset
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                );
            }
            let help = if !state.notice.is_empty() {
                state.notice
            } else if state.system_shortcuts() {
                l.portal_keys()
            } else if state.keys[..2].contains(&false) {
                l.busy_key()
            } else {
                l.shortcut_help()
            };
            body = body.push(container(text(help).size(12).style(subtle)).height(38));
            if state.updater.portable {
                use super::updates::Intent;
                let u = &state.updater;
                let enabled = state.prefs.auto_update_check;
                let automatic = iced::widget::checkbox(state.prefs.auto_update_check)
                    .style(move |theme, status| {
                        let p = palette(theme);
                        let hover = matches!(status, iced::widget::checkbox::Status::Hovered { .. });
                        iced::widget::checkbox::Style {
                            background: (if enabled {
                                p.accent
                            } else if hover {
                                p.hover
                            } else {
                                p.paper
                            })
                            .into(),
                            icon_color: p.paper,
                            text_color: Some(p.ink),
                            border: border::rounded(4).width(1).color(if enabled {
                                p.accent
                            } else {
                                p.muted
                            }),
                        }
                    })
                    .size(16)
                    .text_size(13)
                    .label(l.auto_check())
                    .on_toggle(|on| {
                        Message::Control(state.card.key, state.seq, Control::Update(Intent::Automatic(on)))
                    });
                let check = action(
                    state,
                    if u.checking() { l.checking() } else { l.check_update() },
                    Control::Update(Intent::Check),
                    false,
                )
                .width(161)
                .on_press_maybe(u.can_check().then_some(Message::Control(
                    state.card.key,
                    state.seq,
                    Control::Update(Intent::Check),
                )));
                let status = text(u.status(l)).size(12).style(subtle).width(Fill);
                let mut details = row![status].spacing(6).align_y(Alignment::Center);
                if u.ready() || u.can_download() {
                    let (label, intent) = if u.ready() {
                        (l.install_update(), Intent::Install)
                    } else {
                        (l.download(), Intent::Download)
                    };
                    details = details.push(action(state, label, Control::Update(intent), true).width(148));
                }
                body = body
                    .push(row![automatic, Space::new().width(Fill), check].align_y(Alignment::Center))
                    .push(container(details).center_y(36));
            }
            body = body.push(
                text(if !state.reachable() {
                    l.unreachable()
                } else if cfg!(unix) && !state.tray {
                    l.launcher()
                } else if !state.tray {
                    l.tray_failed()
                } else {
                    l.resident()
                })
                .size(12)
                .style(subtle),
            );
            let help = action(state, l.help_title(), Control::Help(super::support::Intent::Hub), false)
                .width(Fill);
            body = if state.updater.available() {
                let notes = action(state, l.whats_new(), Control::Help(super::support::Intent::Offer), false)
                    .width(Fill);
                body.push(row![help, notes].spacing(6))
            } else {
                body.push(help)
            };
            body = body.push(action(state, l.ai_title(), Control::Page(Page::Ai), false).width(Fill));
            let quit = action(state, l.quit_app(), Control::Quit, false).width(Fill);
            #[cfg(windows)]
            return body.push(
                row![
                    integration::choice(
                        state,
                        l.windows_integration(),
                        super::integration::Intent::Open,
                        true
                    )
                    .width(Fill),
                    quit
                ]
                .spacing(6),
            );
            #[cfg(not(windows))]
            return body.push(quit);
        }
        #[cfg(unix)]
        Page::Pick(append) => {
            use crate::platform::native::CaptureTarget;
            let lang = state.lang;
            let title = if append { lang.add_capture() } else { lang.capture() };
            #[cfg(target_os = "linux")]
            let screen = if crate::platform::native::wayland() {
                lang.desktop_screen()
            } else {
                lang.choose_monitor()
            };
            #[cfg(target_os = "macos")]
            let screen = lang.main_screen();
            body = body
                .push(text(title).size(14).font(BOLD))
                .push(action(state, lang.area(), Control::Pick(CaptureTarget::Area), true).width(Fill))
                .push(action(state, lang.window(), Control::Pick(CaptureTarget::Window), false).width(Fill))
                .push(action(state, screen, Control::Pick(CaptureTarget::Screen), false).width(Fill));
            #[cfg(target_os = "linux")]
            if super::native::wayland() {
                body = body.push(action(state, lang.system_picker(), Control::Pick(CaptureTarget::DesktopPicker), false).width(Fill));
            }
            return body;
        }
        Page::History => {
            body = body.push(text(state.lang.recent_title()).size(13).style(subtle));
            if state.jobs.is_empty() {
                return body.push(text(state.lang.no_history()).size(14));
            }
            for (i, job) in state.jobs.iter().enumerate() {
                let label = format!(
                    "{}   ·   {}   ·   {} × {} px{}",
                    if i == 0 { state.lang.latest().to_string() } else { (i + 1).to_string() },
                    state.lang.shots(job.photos.len()),
                    job.photos[0].width_px,
                    job.photos[0].height_px,
                    if job.result.is_some() { state.lang.result() } else { "" }
                );
                body = body.push(action(state, label, Control::Select(job.id.clone()), false).width(Fill));
            }
            body = body
                .push(action(state, state.lang.clear_all(), Control::Page(Page::Clear), false).width(Fill));
            return body.push(text(state.lang.number_hint()).size(12).style(subtle));
        }
        Page::Main => return column![header(state), photos(state)].spacing(5),
        Page::Folded => {
            return column![container(
                row![
                    logo(26.),
                    action(state, state.lang.expand(count), Control::Page(Page::Main), true).width(Fill),
                    open_settings(state),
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
    let entry = |item, glyph, label: &'static str, hint: Option<String>| {
        let mut content = row![symbol(glyph, 16.), text(label).size(13.5), Space::new().width(Fill)]
            .spacing(10)
            .align_y(Alignment::Center);
        if let Some(key) = hint {
            content = content.push(
                text(key.clone())
                    .font(iced::Font::with_name("Segoe UI"))
                    .size(if key.len() > 15 { 10 } else { 12 })
                    .style(subtle),
            );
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
    let shortcut = |i: usize| {
        Some(if state.keys[i] {
            state.prefs.get(Binding::ALL[i]).label()
        } else {
            state.lang.unbound().to_owned()
        })
    };
    let badge = state.updater.badge(state.lang);
    let capture_hint = shortcut(0);
    #[cfg(windows)]
    let capture_hint = if state.windows.active.is_some() {
        Some(if state.keys[0] { format!("{} · PrtSc", state.prefs.capture.label()) } else { "PrtSc".into() })
    } else {
        capture_hint
    };
    container(column![
        container(header).padding([0, 6]).center_y(40),
        divider(),
        entry(Item::Capture, CAPTURE, state.lang.capture(), capture_hint),
        entry(Item::Recent, HISTORY, state.lang.recent(), shortcut(1)),
        divider(),
        entry(Item::Settings, SETTINGS, state.lang.settings(), badge),
        entry(Item::Video, EDIT, state.lang.video(),None),
        entry(Item::Quit, '\u{e7e8}', state.lang.quit(), None),
    ])
    .padding(iced::Padding { top: 6., ..iced::Padding::new(8.) })
    .width(Fill)
    .height(Fill)
    .style(frame)
    .into()
}

pub(super) fn view(state:&Trial,id:window::Id)->Element<'_,Message>{
    let content=base_view(state,id);
    if id==state.card.key.id{
        if let Some(label)=state.focus_label(){
            return stack![content,container(container(text(label).size(13).font(BOLD)).style(panel).padding(6)).align_bottom(Fill).center_x(Fill)].into()
        }
    }
    content
}

fn base_view(state: &Trial, id: window::Id) -> Element<'_, Message> {
    if let Some(pin) = state.tools.pin.as_ref().filter(|pin| pin.id == id) {
        let handle = mouse_area(container(text("SnapperDrop").size(12)).center_y(30).width(Fill))
            .interaction(mouse::Interaction::Move).on_press(Message::PinDrag(id));
        let close = button(text("×").size(15)).padding([3,9]).on_press(Message::Close(id));
        let preview = image(pin.image.clone()).width(Fill).height(Fill).content_fit(iced::ContentFit::Contain);
        return container(column![row![handle,close].align_y(Alignment::Center),preview])
            .padding([0,4]).width(Fill).height(Fill).style(frame).into();
    }
    if id == state.card.key.id && matches!(state.page, Page::Support(_) | Page::Tools | Page::Video | Page::Ai | Page::AiRequest) {
        let tools = container(content(state)).padding([0,PAD as u16]).width(Fill);
        return container(iced::widget::scrollable(tools).height(Fill))
            .width(Fill).height(Fill).style(frame).into();
    }
    if let Some(menu) = state.popup.as_ref().filter(|menu| menu.id == id) {
        return tray_menu(state, menu);
    }
    if id != state.card.key.id {
        return Space::new().into();
    }
    if state.page == Page::Settings {
        let settings = container(content(state)).padding([0, PAD as u16]).width(Fill);
        return container(iced::widget::scrollable(settings).id("windows-settings").height(Fill))
            .width(Fill)
            .height(Fill)
            .style(frame)
            .into();
    }
    let body =
        if state.page == Page::Main && !state.fixtures { main_card(state) } else { content(state).into() };
    container(body).padding([0, PAD as u16]).width(Fill).height(Fill).style(frame).into()
}
