use super::*;
use crate::iced_ui::support::{installation, Section};

fn bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1024 * 1024 {
        format!("{:.1} KiB", n as f64 / 1024.)
    } else {
        format!("{:.1} MiB", n as f64 / 1048576.)
    }
}
pub(super) fn panel(state: &Trial, page: Section) -> Element<'_, Message> {
    let l = state.lang;
    let help = &state.help;
    let title = match page {
        Section::Hub => l.help_title(),
        Section::Welcome => l.welcome(),
        Section::Guide => l.quick_guide(),
        Section::Notes => l.whats_new(),
        Section::Disk => l.disk_title(),
        Section::Diagnostics => l.diag_title(),
    };
    let hint = |label| text(label).size(13).style(subtle);
    let mut body = iced::widget::column![text(title).size(18).font(BOLD)].spacing(9);
    match page {
        Section::Welcome | Section::Guide => {
            let permission = if cfg!(windows) {
                l.guide_win()
            } else if cfg!(target_os = "macos") {
                l.guide_mac()
            } else {
                l.guide_linux()
            };
            body = body
                .push(text(l.guide_copy()).size(14))
                .push(
                    text(format!(
                        "{}  ·  {}",
                        l.capture(),
                        state.shortcut_label(Binding::Capture)
                    ))
                    .font(BOLD)
                    .size(14),
                )
                .push(hint(permission))
                .push(hint(l.guide_keys()));
        }
        Section::Hub => body = body.push(hint(l.guide_keys())).push(hint(l.diag_help())),
        Section::Notes => {
            let kind = installation();
            body = body
                .push(
                    text(format!(
                        "v{}  ·  {}",
                        env!("CARGO_PKG_VERSION"),
                        if kind == "Local" { l.local_version() } else { kind }
                    ))
                    .size(14),
                )
                .push(text(l.release_summary()).size(14))
                .push(hint(l.video_encoder()));
            if !state.updater.portable {
                body = body.push(hint(l.package_updates()));
            }
        }
        Section::Diagnostics => body = body.push(hint(l.diag_help())),
        Section::Disk => {
            if let Some(u) = &help.usage {
                let value = |v: Option<u64>| v.map(bytes).unwrap_or_else(|| "—".into());
                for (label, result) in [
                    (l.disk_saved(), value(u.saved)),
                    (l.disk_free(), value(u.free)),
                    (l.disk_protected(), bytes(u.protected)),
                    (l.disk_cleanable(), bytes(u.eligible)),
                ] {
                    body = body.push(row![
                        text(label).size(14).width(Fill),
                        text(result).size(14).font(BOLD)
                    ]);
                }
                if u.partial || u.saved.is_none() || u.free.is_none() {
                    body = body.push(hint(l.disk_partial()));
                }
            }
            if let Some((size, skipped)) = help.removed {
                body = body.push(
                    text(format!(
                        "{} {}  ·  {} {skipped}",
                        l.disk_freed(),
                        bytes(size),
                        l.disk_skipped()
                    ))
                    .size(13),
                );
            }
            body = body.push(hint(l.disk_intro()));
        }
    }
    if help.pending {
        body = body.push(hint(l.disk_busy()));
    }
    if help.failed {
        body = body.push(hint(l.support_error()));
    }
    if help.saved {
        body = body.push(hint(l.diag_saved()));
    }
    if page == Section::Diagnostics {
        body = body.push(
            iced::widget::scrollable(text(&help.preview).font(iced::Font::MONOSPACE).size(12)).height(200),
        );
    }
    for (i, (label, control)) in state.help_choices().into_iter().enumerate() {
        let active = help.focus.map_or(label == l.first_photo(), |n| i == n);
        body = body.push(action(state, label, control, active).width(Fill));
    }
    body.into()
}
