use super::super::integration::{Intent, PrintStatus};
use super::*;
use crate::platform::native::integration::{Login, Settings};
use iced::widget::column;

pub(super) fn choice<'a>(
    state: &Trial,
    label: &str,
    intent: Intent,
    primary: bool,
) -> button::Button<'a, Message> {
    let focus = state.windows.focus == Some(intent);
    let enabled =
        state.integration_actions().contains(&intent) && state.binding.is_none() && state.work.is_none();
    button(text(label.to_owned()).size(13).center().width(Fill))
        .on_press_maybe(enabled.then_some(Message::Control(
            state.card.key,
            state.seq,
            Control::Windows(intent),
        )))
        .padding([7, 6])
        .style(move |theme, status| {
            let mut s = paint(if primary && enabled { Kind::Accent } else { Kind::Soft })(theme, status);
            if focus {
                s.border = s.border.width(2).color(palette(theme).accent);
            }
            s
        })
}

pub(super) fn panel(state: &Trial) -> Element<'_, Message> {
    let w = &state.windows;
    let l = state.lang;
    let offered = w.offered(state.prefs);
    let status = if w.busy() {
        l.pending()
    } else {
        match w.status {
            PrintStatus::Conflict => l.print_conflict(),
            PrintStatus::ReleaseFailed => l.print_release_failed(),
            PrintStatus::SaveFailed => l.print_saved_error(),
            PrintStatus::Unavailable => l.print_unavailable(),
            PrintStatus::Normal if w.active.is_some() => l.print_ok(),
            PrintStatus::Normal => l.inactive_now(),
        }
    };
    let note = |s: &'static str| text(s).size(12).style(subtle);
    let title = |s: &'static str| text(s).size(13).font(BOLD).width(Fill);
    let mut body = column![
        text(l.windows_integration()).font(BOLD).size(16),
        row![
            title(l.print_capture()),
            choice(
                state,
                if offered { l.turn_off() } else { l.turn_on() },
                Intent::Print(!offered),
                !offered
            )
            .width(86)
        ]
        .align_y(Alignment::Center),
        text(format!("{}  {}", l.while_running(), state.prefs.capture.label())).size(12).style(subtle),
        text(status).size(12),
    ]
    .spacing(7);
    if w.status != PrintStatus::Normal {
        body = body.push(
            text(format!(
                "{} · {}",
                if w.active.is_some() { l.active_now() } else { l.inactive_now() },
                if state.prefs.print_screen_enabled { l.on_restart() } else { l.off_restart() }
            ))
            .size(12)
            .font(BOLD),
        );
    }
    let mut keyboard =
        row![choice(state, l.keyboard_settings(), Intent::Settings(Settings::Keyboard), false).width(Fill)]
            .spacing(6);
    if offered {
        keyboard = keyboard.push(choice(state, l.retry_hotkey(), Intent::Retry, true).width(80));
    }
    body = body.push(note(l.print_tip())).push(keyboard);
    if w.fallback == Some(Settings::Keyboard) {
        body = body.push(note(l.keyboard_path()));
    }
    let login = if w.reading() {
        l.checking()
    } else {
        match w.login {
            Login::Registered => l.login_registered(),
            Login::Off => l.login_off(),
            Login::Enabled => l.login_enabled(),
            Login::Foreign => l.login_foreign(),
            Login::Unknown => l.login_unknown(),
            Login::UserDisabled => l.login_disabled(),
            Login::PolicyOn => l.policy_on(),
            Login::PolicyOff => l.policy_off(),
        }
    };
    let (label, toggle) = if !w.login.editable() {
        (l.retry_hotkey(), Intent::Refresh)
    } else if w.login.enabled() {
        (l.turn_off(), Intent::Login(false))
    } else {
        (l.turn_on(), Intent::Login(true))
    };
    body = body
        .push(iced::widget::rule::horizontal(1))
        .push(
            row![
                title(l.login_title()),
                choice(state, label, toggle, toggle == Intent::Login(true)).width(86)
            ]
            .align_y(Alignment::Center),
        )
        .push(note(login));
    if w.change_failed {
        body = body.push(note(l.login_failed()));
    }
    let tray = state.prefs.start_in_tray;
    body = body.push(
        row![
            text(l.login_tray()).size(13).width(Fill),
            choice(state, if tray { l.use_tray() } else { l.use_card() }, Intent::Tray(!tray), tray)
                .width(86)
        ]
        .align_y(Alignment::Center),
    );
    if w.tray_save_failed {
        body = body.push(note(l.login_tray_failed()));
    }
    body = body
        .push(choice(state, l.startup_settings(), Intent::Settings(Settings::Startup), false).width(Fill));
    if w.fallback == Some(Settings::Startup) {
        body = body.push(note(l.startup_path()));
    }
    iced::widget::scrollable(body.padding(iced::Padding { right: 12., bottom: 12., ..Default::default() }))
        .width(Fill)
        .height(Fill)
        .id("windows-integration")
        .into()
}
