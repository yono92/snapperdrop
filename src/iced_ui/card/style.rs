//! 카드 전체가 Iced에서 전달한 시스템 테마를 공유한다.
use iced::{
    border, color, font,
    widget::{button, container, text},
    Color, Font, Theme,
};

pub(super) struct Palette {
    pub paper: Color,
    pub ink: Color,
    pub muted: Color,
    pub line: Color,
    pub soft: Color,
    pub hover: Color,
    pub mint: Color,
    pub mint_hover: Color,
    pub accent: Color,
    pub danger: Color,
}

pub(super) fn palette(theme: &Theme) -> Palette {
    if theme.extended_palette().is_dark {
        Palette {
            paper: color!(0x25262b),
            ink: color!(0xf6f6f7),
            muted: color!(0xbcc0c8),
            line: color!(0x414249),
            soft: color!(0x303136),
            hover: color!(0x3c3e44),
            mint: color!(0x10544f),
            mint_hover: color!(0x176a61),
            accent: color!(0x9bffda),
            danger: color!(0xff9a9f),
        }
    } else {
        Palette {
            paper: Color::WHITE,
            ink: color!(0x222328),
            muted: color!(0x62656c),
            line: color!(0xe2e3e6),
            soft: color!(0xf5f6f7),
            hover: color!(0xeceef0),
            mint: color!(0xcdf9e6),
            mint_hover: color!(0xb3f3da),
            accent: color!(0x0d5449),
            danger: color!(0xb42335),
        }
    }
}

pub(super) fn subtle(theme: &Theme) -> text::Style {
    text::Style { color: Some(palette(theme).muted) }
}

pub(super) fn panel(theme: &Theme) -> container::Style {
    let p = palette(theme);
    container::Style::default().background(p.soft).border(border::rounded(8))
}

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Plain,
    Soft,
    Accent,
    Danger,
    Close,
}

pub(super) fn paint(kind: Kind) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let p = palette(theme);
        let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, fg) = match kind {
            Kind::Accent => (if hover { p.mint_hover } else { p.mint }, p.accent),
            Kind::Close if hover => (color!(0xcf3846), Color::WHITE),
            Kind::Danger => (if hover { p.hover } else { Color::TRANSPARENT }, p.danger),
            Kind::Soft => (if hover { p.hover } else { p.soft }, p.ink),
            _ => (if hover { p.hover } else { Color::TRANSPARENT }, p.ink),
        };
        button::Style {
            background: Some(bg.into()),
            text_color: if status == button::Status::Disabled { p.muted } else { fg },
            border: border::rounded(8),
            ..Default::default()
        }
    }
}

pub(super) const BOLD: Font = Font { weight: font::Weight::Bold, ..crate::platform::native::FONT };
#[cfg(windows)]
pub(super) const BRAND: Font = Font { weight: font::Weight::Bold, ..Font::with_name("Segoe UI") };
#[cfg(unix)]
pub(super) const BRAND: Font = BOLD;

// Windows 11의 시스템 아이콘 글꼴을 사용해 배율에 관계없이 선을 선명하게 표시한다.
pub(super) const HISTORY: char = '\u{e81c}';
pub(super) const MORE: char = '\u{e712}';
pub(super) const CLOSE: char = '\u{e711}';
pub(super) const COPY: char = '\u{e8c8}';
pub(super) const EDIT: char = '\u{e70f}';
pub(super) const ADD: char = '\u{e710}';
pub(super) const CAPTURE: char = '\u{e722}';
pub(super) const SETTINGS: char = '\u{e713}';
pub(super) const TRASH: char = '\u{e74d}';
pub(super) const BACK: char = '\u{e72b}';

pub(super) fn symbol(icon: char, size: f32) -> iced::Element<'static, crate::iced_ui::Message> {
    #[cfg(unix)]
    if icon == COPY {
        use iced::widget::{stack, Space};
        let sheet = || {
            container(Space::new()).width(size * 0.57).height(size * 0.68).style(|theme: &Theme| {
                container::Style::default()
                    .background(palette(theme).paper)
                    .border(border::rounded(1.5).width(1.2).color(palette(theme).ink))
            })
        };
        let pair = stack![
            container(sheet()).width(size * 0.83).height(size * 0.94),
            container(sheet()).align_right(size * 0.83).align_bottom(size * 0.94),
        ];
        return container(pair).center(size + 2.).into();
    }
    #[cfg(unix)]
    let icon = match icon {
        HISTORY => '↶',
        MORE => '…',
        CLOSE => '×',
        EDIT => '✎',
        ADD => '+',
        CAPTURE => '⊞',
        SETTINGS => '⚙',
        TRASH => '−',
        BACK => '←',
        _ => icon,
    };
    #[cfg(unix)]
    let font = Font::DEFAULT;
    #[cfg(windows)]
    let font = Font::with_name("Segoe Fluent Icons");
    text(icon.to_string())
        .font(font)
        .size(size)
        .width(size + 2.)
        .height(size + 2.)
        .line_height(1.)
        .center()
        .into()
}
