use crate::{
    app::desktop::{invoke, quit},
    domain::launch::{Action, Key, KeyState},
};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle,
};
use tauri_plugin_global_shortcut::{
    Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState,
};

pub fn tray(app: &AppHandle) -> tauri::Result<()> {
    let capture = MenuItem::with_id(app, "capture", "영역 캡처", true, None::<&str>)?;
    let recent = MenuItem::with_id(app, "recent", "최근 캡처 열기", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let exit = MenuItem::with_id(app, "quit", "SnapperDrop 종료", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture, &recent])?;
    #[cfg(all(windows, target_arch = "x86_64"))]
    if crate::app::update::enabled(app) {
        let updates = MenuItem::with_id(app, "updates", "업데이트 확인", true, None::<&str>)?;
        menu.append(&updates)?;
        crate::app::update::attach_menu(app, updates);
    }
    menu.append(&separator)?;
    menu.append(&exit)?;
    let icon = Image::from_bytes(include_bytes!("../../icons/tray.png"))?;
    TrayIconBuilder::with_id("snapperdrop")
        .menu(&menu)
        .tooltip("SnapperDrop")
        .icon(icon)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => invoke(app, Action::Capture),
            "recent" => invoke(app, Action::Recent),
            #[cfg(all(windows, target_arch = "x86_64"))]
            "updates" => crate::app::update::from_tray(app),
            "quit" => { let _ = quit(app); }
            _ => (),
        })
        .build(app)?;
    Ok(())
}

fn binding(action: Action, fallback: bool) -> (Shortcut, String) {
    #[cfg(target_os = "macos")]
    let (modifier, prefix) = (Modifiers::SUPER, "Cmd");
    #[cfg(not(target_os = "macos"))]
    let (modifier, prefix) = (Modifiers::CONTROL, "Ctrl");
    let (code, key) = match (action, fallback) {
        (Action::Capture, false) => (Code::F9, "F9"),
        (Action::Recent, false) => (Code::F10, "F10"),
        (Action::Capture, true) => (Code::F7, "F7"),
        (Action::Recent, true) => (Code::F8, "F8"),
    };
    let shortcut = Shortcut::new(Some(modifier | Modifiers::SHIFT), code);
    (shortcut, format!("{prefix}+Shift+{key}"))
}

pub fn register(app: &AppHandle, action: Action, fallback: bool) -> Key {
    let (shortcut, label) = binding(action, fallback);
    let pressed = AtomicBool::new(false);
    let result = app.global_shortcut().on_shortcut(shortcut, move |app, _, event| {
        let down = event.state == ShortcutState::Pressed;
        if !pressed.swap(down, Ordering::Relaxed) && down { invoke(app, action); }
    });
    if result.is_ok() { return Key::active(&label); }
    if fallback { return Key::state(KeyState::Unavailable); }
    Key::conflict(&binding(action, true).1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_shortcuts_are_distinct() {
        let mut shortcuts = std::collections::BTreeSet::new();
        for action in [Action::Capture, Action::Recent] {
            for fallback in [false, true] {
                let (binding, label) = binding(action, fallback);
                assert!(shortcuts.insert(binding.id()));
                assert!(label.contains("+Shift+F"));
            }
        }
    }
}
