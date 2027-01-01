use super::*;
use crate::{
    iced_ui::ai::{Client, Intent, Stage},
    mcp::Tool,
};
use iced::widget::{checkbox, column};

pub(super) fn panel(state: &Trial) -> Column<'_, Message> {
    let l = state.lang;
    let prefs = state.prefs;
    let toggle = |label, value, allowed, intent: fn(bool) -> Intent| {
        let item = checkbox(value).label(label).size(16).text_size(13);
        if allowed {
            item.on_toggle(move |v| Message::Control(state.card.key, state.seq, Control::Ai(intent(v))))
        } else {
            item
        }
    };
    let copy = |label, client| action(state, label, Control::Ai(Intent::Copy(client)), false).width(Fill);
    let notice = if state.mcp_failed {
        l.ai_bind()
    } else {
        state.notice
    };
    column![
        text(l.ai_title()).font(BOLD).size(16),
        text(l.ai_privacy()).size(12).style(subtle),
        toggle(l.ai_enable(), prefs.mcp_enabled, true, Intent::Enabled),
        toggle(l.ai_recent(), prefs.mcp_recent, prefs.mcp_enabled, Intent::Recent),
        toggle(
            l.ai_groups(),
            prefs.mcp_groups,
            prefs.mcp_enabled && prefs.mcp_recent,
            Intent::Groups
        ),
        text(l.ai_config()).font(BOLD).size(14),
        text(l.ai_config_help()).size(12).style(subtle),
        row![
            copy("Codex", Client::Codex),
            copy("Claude Desktop", Client::Desktop)
        ]
        .spacing(6),
        row![copy("Cursor", Client::Cursor), copy("VS Code", Client::Code)].spacing(6),
        text(notice).size(12),
    ]
    .spacing(11)
    .width(Fill)
}

pub(super) fn review(state: &Trial) -> Column<'_, Message> {
    let l = state.lang;
    let Some(p) = &state.mcp else { return column![] };
    let id = p.request.id;
    let title = match p.request.tool {
        Tool::Region => l.area(),
        Tool::Window => l.window(),
        #[cfg(target_os = "linux")]
        Tool::Screen if super::super::native::wayland() => l.desktop_screen(),
        #[cfg(target_os = "macos")]
        Tool::Screen => l.main_screen(),
        #[cfg(target_os = "linux")]
        Tool::Screen => l.choose_monitor(),
        #[cfg(windows)]
        Tool::Screen => l.screen(),
        Tool::Latest => l.ai_latest(),
        Tool::Group => l.ai_group(),
    };
    let mut body = column![
        text(l.ai_request()).size(12).style(subtle),
        text(title).size(16).font(BOLD),
        text(l.ai_check()).size(13),
    ]
    .spacing(10)
    .width(Fill);
    let mut controls =
        row![action(state, l.cancel(), Control::Ai(Intent::Cancel(id)), false).width(Fill)].spacing(8);
    match &p.stage {
        Stage::Ask => {
            body = body.push(text(l.ai_choose()).size(13).style(subtle));
            controls =
                controls.push(action(state, l.ai_start(), Control::Ai(Intent::Start(id)), true).width(Fill));
        }
        Stage::Selecting(_) | Stage::Preparing => body = body.push(text(l.ai_preparing()).size(13)),
        Stage::Review(_, previews) => {
            for (i, preview) in previews.iter().enumerate() {
                if previews.len() > 1 {
                    body = body.push(
                        text(format!("{} / {}", i + 1, previews.len()))
                            .size(12)
                            .style(subtle),
                    );
                }
                body = body.push(
                    image(preview.clone())
                        .width(Fill)
                        .height(185)
                        .content_fit(iced::ContentFit::Contain),
                );
            }
            controls =
                controls.push(action(state, l.ai_share(), Control::Ai(Intent::Send(id)), true).width(Fill));
        }
    }
    body.push(controls).push(Space::new().height(6))
}
