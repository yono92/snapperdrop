#[cfg(all(feature = "shell-tauri", feature = "shell-iced"))]
compile_error!("Select only one SnapperDrop shell");
#[cfg(not(any(feature = "shell-tauri", feature = "shell-iced")))]
compile_error!("Select a SnapperDrop shell");

fn main() {
    configure_updates();
    #[cfg(feature = "shell-tauri")]
    configure_tauri();
}

#[cfg(feature = "shell-tauri")]
fn configure_tauri() {
    let manifest = tauri_build::AppManifest::new().commands(&[
        "get_snapshot", "read_thumbnail", "start_drag", "hide_card",
        "begin_capture", "submit_region", "cancel_region",
        "copy_photo", "show_recent", "remove_photo", "forget_job",
        "compose_photo", "restore_photos",
        "card_ready", "desktop_status", "try_shortcut", "quit_app",
        "get_update_status", "check_update", "set_update_checks",
        "download_update", "cancel_update", "install_update",
    ]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("앱 권한과 빌드 구성을 확인하세요");
}

// 실행 환경 변수로 배포처를 바꿀 수 없다. 선택한 채널의 공개 정보만 바이너리에 포함한다.
fn configure_updates() {
    use serde_json::{json, Value};
    use std::env;
    println!("cargo:rerun-if-changed=update-channels.json");
    println!("cargo:rerun-if-env-changed=TAURI_CONFIG");
    let cfg: Value = serde_json::from_str(&env::var("TAURI_CONFIG").unwrap_or_else(|_| "{}".into()))
        .expect("Tauri 빌드 설정을 확인하세요");
    let test = env::var_os("CARGO_FEATURE_UPDATE_TEST").is_some();
    let prod = env::var_os("CARGO_FEATURE_UPDATE_PRODUCTION").is_some();
    #[cfg(feature = "shell-iced")]
    assert!(!test && !prod, "006 시험 빌드에서는 업데이트 채널을 지정할 수 없습니다");
    if !test && !prod {
        assert!(cfg.pointer("/plugins/updater").is_none() &&
            cfg.pointer("/bundle/createUpdaterArtifacts").is_none_or(|v| v.as_bool() == Some(false)),
            "채널을 지정하지 않은 업데이트 설정입니다");
        println!("cargo:rustc-env=SNAPPER_UPDATE_POLICY=null");
        return;
    }
    assert!(test != prod && env::var("TARGET").ok().as_deref() == Some("x86_64-pc-windows-msvc"),
        "Windows x64 빌드에서 한 채널만 선택하세요");
    let channels: Value = serde_json::from_str(include_str!("update-channels.json"))
        .expect("검토한 채널 설정이 필요합니다");
    let name = if test { "test" } else { "production" };
    let policy = &channels[name];
    let endpoint = policy["endpoint"].as_str().filter(|s| s.starts_with("https://"))
        .expect("검토한 배포처가 없습니다");
    let key = policy["pubkey"].as_str().filter(|s| !s.is_empty())
        .expect("검토한 공개 키가 없습니다");
    let other = &channels[if test { "production" } else { "test" }];
    assert!(other["endpoint"] != endpoint && other["pubkey"] != key, "시험 설정과 운영 설정을 분리하세요");
    let expected = json!({
        "pubkey": key, "endpoints": [endpoint], "requireSignedVersion": true,
        "allowDowngrades": false, "windows": { "installMode": "passive" }
    });
    assert!(cfg["plugins"]["updater"] == expected && cfg["bundle"]["createUpdaterArtifacts"] == true,
        "승인한 배포 설정과 일치하지 않습니다");
    println!("cargo:rustc-env=SNAPPER_UPDATE_POLICY={policy}");
}
