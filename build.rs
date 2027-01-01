use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icons/SnapperDrop.ico");
    println!("cargo:rerun-if-env-changed=SNAPPERDROP_CANDIDATE");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var("HOST").is_ok_and(|host| host.ends_with("apple-darwin"))
    {
        let source = "src/platform/native/macos/recording.m";
        println!("cargo:rerun-if-changed={source}");
        let arch = if env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64") {
            "arm64"
        } else {
            "x86_64"
        };
        let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
        let obj = out.join("recording.o");
        let status = Command::new("xcrun")
            .args([
                "clang",
                "-fobjc-arc",
                "-fblocks",
                "-arch",
                arch,
                "-O2",
                "-c",
                source,
                "-o",
            ])
            .arg(&obj)
            .status()
            .expect("Xcode command line tools");
        assert!(status.success(), "compile ScreenCaptureKit adapter");
        assert!(Command::new("xcrun")
            .args(["ar", "rcs"])
            .arg(out.join("libsdrecording.a"))
            .arg(obj)
            .status()
            .unwrap()
            .success());
        println!("cargo:rustc-link-search=native={}", out.display());
        println!("cargo:rustc-link-lib=static=sdrecording");
        for library in [
            "AppKit",
            "ApplicationServices",
            "Carbon",
            "AVFoundation",
            "CoreMedia",
            "CoreVideo",
            "CoreGraphics",
        ] {
            println!("cargo:rustc-link-lib=framework={library}");
        }
        println!("cargo:rustc-link-arg=-Wl,-weak_framework,ScreenCaptureKit");
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = out.join("snapperdrop.rc");
    let version = env!("CARGO_PKG_VERSION");
    let description = if env::var_os("SNAPPERDROP_CANDIDATE").is_some() {
        "SnapperDrop candidate"
    } else {
        "SnapperDrop"
    };
    let revision = env!("CARGO_PKG_VERSION_PRE")
        .strip_prefix("preview.")
        .and_then(|s| s.parse::<u16>().ok())
        .unwrap_or(0);
    let numbers = format!(
        "{},{},{},{revision}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let resource = format!(
        r#"1 ICON "icons/SnapperDrop.ico"
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "{description}\0"
            VALUE "ProductName", "SnapperDrop\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "ProductVersion", "{version}\0"
            VALUE "OriginalFilename", "SnapperDrop.exe\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    fs::write(&rc, resource).expect("write Windows resources");

    // Link the resources to the app only, never to a library or test runner.
    let msvc = env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    let object = out.join(if msvc { "snapperdrop.res" } else { "snapperdrop.o" });
    let status = if msvc {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&object)
            .arg(&rc)
            .status()
            .expect("run rc.exe from a Windows SDK Developer Command Prompt")
    } else {
        Command::new("windres")
            .args(["-O", "coff", "-i"])
            .arg(&rc)
            .arg("-o")
            .arg(&object)
            .status()
            .expect("run windres from the Windows GNU toolchain")
    };
    assert!(
        status.success(),
        "compiling Windows icon and version resources failed"
    );
    println!("cargo:rustc-link-arg-bin=snapperdrop={}", object.display());
}
