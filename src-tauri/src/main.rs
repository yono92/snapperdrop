#![cfg_attr(any(not(debug_assertions), feature = "shell-iced"), windows_subsystem = "windows")]

fn main() {
    snapperdrop_lib::run();
}
