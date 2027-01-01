use super::*;
use crate::storage::video::Rate as Level;
use crate::{
    iced_ui::video::{millis, Intent},
    platform::native::CaptureTarget,
    storage::video::{self, Stage},
};
use iced::widget::{checkbox, slider};
use video::{Format, Mode};
use Intent::*;

fn time(ms: u32) -> String {
    format!("{:02}:{:02}.{:01}", ms / 60000, (ms / 1000) % 60, (ms / 100) % 10)
}
pub(super) fn panel(s: &Trial) -> Element<'_, Message> {
    let l = s.lang;
    let v = &s.video;
    let tap = |label, intent, primary| action(s, label, Control::Video(intent), primary).width(Fill);
    let message = move |i| Message::Control(s.card.key, s.seq, Control::Video(i));
    let hint = |label| text(label).size(12).style(subtle);
    let mut body = Column::new().spacing(9).width(Fill);
    if !s.status.is_empty() {
        body = body.push(hint(s.status));
    }
    if let Some(session) = &v.session {
        let stage = session.stage();
        let title = match stage {
            Stage::Live => l.video_live(),
            Stage::Paused => l.video_paused(),
            Stage::Saving | Stage::Cancelled => l.video_saving(),
            _ => l.video_ready(),
        };
        let a = &session.options;
        let audio = match (a.microphone, a.system) {
            (true, true) => format!("{} + {}", l.video_mic(), l.video_audio()),
            (false, true) => l.video_audio().into(),
            (true, false) => l.video_mic().into(),
            _ => l.video_mute().into(),
        };
        let head = row![
            text(if v.confirm { l.video_cancel() } else { title })
                .font(BOLD)
                .size(16),
            Space::new().width(Fill),
            text(time(millis(session.elapsed()))).font(BOLD).size(19)
        ]
        .align_y(Alignment::Center);
        body = body.push(head).push(
            text(format!(
                "{} · {} · {} FPS · {audio}",
                a.format.label(),
                a.encoder.get().copied().unwrap_or(""),
                a.rate.fps()
            ))
            .size(13)
            .style(subtle),
        );
        #[cfg(target_os = "linux")]
        if let Some([x, y, right, bottom]) = a.crop {
            body = body.push(
                text(format!(
                    "{}   {}% × {}%   (+{}%, +{}%)",
                    l.video_crop(),
                    100 - x - right,
                    100 - y - bottom,
                    x,
                    y
                ))
                .size(12),
            );
        }
        if stage == Stage::Ready {
            if cfg!(target_os = "macos") && a.system {
                body = body.push(hint(l.v_mac_audio()));
            }
            body = body
                .push(hint(l.video_file()))
                .push(row![tap(l.cancel(), Cancel, false), tap(l.video_start(), Start, true)].spacing(8));
        } else if matches!(stage, Stage::Live | Stage::Paused) {
            let left = if v.confirm {
                tap(l.video_back(), Continue, false)
            } else if stage == Stage::Live {
                tap(l.video_pause(), Pause, false)
            } else {
                tap(l.video_resume(), Pause, false)
            };
            body = body.push(row![left, tap(l.video_stop(), Stop, true)].spacing(8));
        }
        return body.into();
    }
    if v.setup || v.movie.is_none() {
        body = body.push(
            row![
                text(l.video()).font(BOLD).size(17),
                Space::new().width(Fill),
                hint(if s.prefs.video_format == Format::WebM {
                    "WebM / VP9"
                } else {
                    "MP4 / H.264"
                })
            ]
            .align_y(Alignment::Center),
        );
        let fmt = s.prefs.video_format;
        let mode = s.prefs.video_mode;
        body = body.push(
            row![
                tap("MP4", Output(Format::Mp4), fmt == Format::Mp4),
                tap("WebM", Output(Format::WebM), fmt == Format::WebM)
            ]
            .spacing(6),
        );
        if fmt == Format::Mp4 {
            body = body
                .push(
                    row![
                        tap(l.v_auto(), Encoding(Mode::Auto), mode == Mode::Auto),
                        tap(l.v_cpu(), Encoding(Mode::Software), mode == Mode::Software),
                        tap(l.v_gpu(), Encoding(Mode::Hardware), mode == Mode::Hardware)
                    ]
                    .spacing(6),
                )
                .push(hint(l.v_auto_hint()));
        } else {
            body = body.push(hint("libvpx-vp9  /  Opus"));
        }
        let opt = |label, r| tap(label, Rate(r), s.prefs.video_fps == r);
        let q = |label, r| tap(label, Quality(r), s.prefs.video_quality == r);
        body = body
            .push(hint(l.video_file()))
            .push(
                row![
                    opt("15 FPS", Level::Low),
                    opt("30 FPS", Level::Standard),
                    opt("60 FPS", Level::High)
                ]
                .spacing(6),
            )
            .push(hint(l.video_quality()))
            .push(
                row![
                    q(l.video_small(), Level::Low),
                    q(l.video_normal(), Level::Standard),
                    q(l.video_best(), Level::High)
                ]
                .spacing(6),
            );
        let toggle = |label, checked, intent| {
            checkbox(checked)
                .label(label)
                .text_size(13)
                .size(16)
                .on_toggle(move |_| message(intent))
        };
        let mut audio = Row::new().spacing(12).push(toggle(l.video_mic(), v.mic, Mic));
        {
            audio = audio.push(toggle(l.video_audio(), v.system, System));
        }
        body = body.push(audio);
        #[cfg(windows)]
        for (i, devices) in v.devices.iter().enumerate() {
            if let Some((_, name)) = devices.first() {
                let title = if i == 0 { l.video_mic() } else { l.video_audio() };
                let label = format!("{title} · {name}  ›");
                body = body.push(action(s, label, Control::Video(Device(i)), false).width(Fill));
            }
        }
        if v.system || v.mic {
            body = body.push(hint(l.video_source()));
        }
        if is_portal() {
            body = body
                .push(toggle(l.video_pointer(), v.cursor, Cursor))
                .push(hint(l.video_fx_portal()));
            #[cfg(target_os = "linux")]
            {
                body = body.push(toggle(
                    l.video_crop(),
                    v.crop.is_some(),
                    Crop(if v.crop.is_some() { None } else { Some([10; 4]) }),
                ));
                if let Some(edges) = v.crop {
                    body = body.push(hint(l.video_crop_help()));
                    for (index, label) in [
                        l.video_edge_left(),
                        l.video_edge_top(),
                        l.video_edge_right(),
                        l.video_edge_bottom(),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let current = edges[index];
                        let limit = (95 - edges[index ^ 2]).min(94);
                        body = body.push(
                            row![
                                text(label).size(12).width(52),
                                slider(0..=limit, current, move |n| {
                                    let mut next = edges;
                                    next[index] = n;
                                    message(Crop(Some(next)))
                                }),
                                text(format!("{current}%")).size(12).width(37),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                        );
                    }
                }
            }
        } else {
            body = body.push(
                row![
                    toggle(l.video_clicks(), v.clicks, Clicks),
                    toggle(l.video_cursor(), v.cursor, Cursor)
                ]
                .spacing(14),
            );
            {
                body = body.push(toggle(l.video_navigation(), v.navigation, Navigation));
                if v.navigation {
                    body = body.push(hint(l.video_navigation_help()));
                    #[cfg(target_os = "linux")]
                    {
                        body = body.push(hint(l.video_fx_x11()));
                    }
                    if cfg!(target_os = "macos") {
                        body = body.push(hint(l.video_fx_mac()));
                    }
                }
            }
            if v.clicks || v.cursor || v.navigation {
                if v.clicks || v.cursor {
                    body = body.push(hint(l.video_fx_note()));
                }
                let label = format!("{}   {}", l.video_fx(), if v.effects { "−" } else { "+" });
                body = body.push(action(s, label, Control::Video(Effects), false).width(Fill));
                if v.effects {
                    let style = s.prefs.video_style;
                    let choices =
                        |values: [&'static str; 3],
                         current: Level,
                         field: fn(&mut video::effects::Style, Level)| {
                            let mut line = Row::new().spacing(5);
                            for (label, value) in
                                values.into_iter().zip([Level::Low, Level::Standard, Level::High])
                            {
                                let mut next = style;
                                field(&mut next, value);
                                line = line.push(tap(label, Style(next), current == value));
                            }
                            line
                        };
                    body = body
                        .push(hint(l.video_fx_size()))
                        .push(choices(
                            [l.video_fx_small(), l.video_fx_medium(), l.video_fx_large()],
                            style.size,
                            |s, r| s.size = r,
                        ))
                        .push(hint(l.video_fx_color()))
                        .push(choices(
                            [l.video_fx_gold(), l.video_fx_mint(), l.video_fx_pink()],
                            style.tint,
                            |s, r| s.tint = r,
                        ))
                        .push(hint(l.video_fx_opacity()))
                        .push(choices(["50%", "80%", "100%"], style.opacity, |s, r| {
                            s.opacity = r
                        }))
                        .push(hint(l.video_fx_duration()))
                        .push(choices(["0.5 s", "1.0 s", "1.8 s"], style.duration, |s, r| {
                            s.duration = r
                        }));
                    if v.navigation {
                        body = body.push(hint(l.video_fx_position())).push(choices(
                            [l.video_fx_left(), l.video_fx_center(), l.video_fx_right()],
                            style.anchor,
                            |s, r| s.anchor = r,
                        ));
                    }
                }
            }
        }
        if cfg!(unix) {
            body = body.push(hint(l.video_hidden()));
        }
        if video::available() {
            let mut picks = Row::new().spacing(6);
            let window_only = cfg!(target_os = "linux") && v.navigation;
            if !is_portal() && !window_only {
                picks = picks.push(tap(l.area(), Pick(CaptureTarget::Area), true));
            }
            #[cfg(target_os = "linux")]
            let crop = is_portal() && v.crop.is_some();
            #[cfg(not(target_os = "linux"))]
            let crop = false;
            if crop {
                #[cfg(target_os = "linux")]
                {
                    if v.crop == Some([0; 4]) {
                        body = body.push(hint(l.video_crop_empty()));
                    } else {
                        picks = picks.push(tap(l.video_crop_pick(), Pick(CaptureTarget::Area), true));
                    }
                }
            } else {
                picks = picks.push(tap(l.window(), Pick(CaptureTarget::Window), window_only));
                if !window_only {
                    picks = picks.push(tap(l.video_display(), Pick(CaptureTarget::Screen), false));
                }
            }
            body = body.push(picks);
        } else {
            body = body.push(hint(l.video_encoder()));
        }
        let mut actions = Row::new().spacing(6);
        if v.movie.is_some() {
            actions = actions.push(tap(l.video_recent(), Recent, false));
        }
        return body
            .push(actions.push(tap(l.open_folder(), Folder, false)))
            .into();
    }
    let movie = v.movie.as_ref().unwrap();
    let format = format!("{} · {}", movie.format.label(), movie.codec);
    let size = if movie.bytes() < 1_000_000 {
        format!("{} KB", movie.bytes().div_ceil(1000))
    } else {
        format!("{:.1} MB", movie.bytes() as f64 / 1_000_000.)
    };
    let info = format!("{}   ·   {}   ·   {size}", format, time(millis(movie.duration)));
    body = body.push(text(info).size(14).font(BOLD));
    if movie.interrupted {
        body = body.push(hint(l.video_short()));
    }
    if movie.audio_late {
        body = body.push(hint(l.video_audio_late()));
    }
    if movie.dropped {
        body = body.push(hint(l.video_drop()));
    }
    if let Some(handle) = &v.still {
        let img = image(handle.clone())
            .height(152)
            .width(Fill)
            .content_fit(iced::ContentFit::Contain);
        body = body.push(drag(
            s,
            container(img).style(super::panel).width(Fill),
            Target::Video,
        ));
    }
    if v.editing {
        return body.push(hint(l.video_saving())).into();
    }
    body = body.push(
        row![
            tap(l.video_play(), Play, false),
            tap(l.open_folder(), Folder, false),
            tap(l.video(), New, true)
        ]
        .spacing(6),
    );
    if movie.format != Format::Gif {
        let length = millis(movie.duration).max(1);
        let line = |title: &'static str, n: u32, kind: fn(u32) -> Intent| {
            row![
                text(title).width(40).size(12),
                slider(0..=length, n, move |x| message(kind(x)))
                    .step(1u32)
                    .on_release(message(Refresh)),
                text(time(n)).width(67).size(12)
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        };
        body = body
            .push(line(l.video_seek(), v.seek, Seek))
            .push(line(l.video_from(), v.start, From))
            .push(line(l.video_to(), v.end, To))
            .push(
                row![
                    tap(l.v_mp4(), Trim(Format::Mp4), false),
                    tap(l.v_webm(), Trim(Format::WebM), false),
                    tap("GIF", Trim(Format::Gif), false)
                ]
                .spacing(6),
            )
            .push(hint(l.video_gif_hint()));
    }
    if v.original.as_ref().is_some_and(|o| o.path != movie.path) {
        body = body.push(tap(l.video_original(), Original, false));
    }
    body.into()
}
fn is_portal() -> bool {
    #[cfg(target_os = "linux")]
    return super::super::native::wayland();
    #[cfg(not(target_os = "linux"))]
    false
}
