//! Native Windows packaging. The application and ordinary builds never run this module.
mod authenticode;
pub(super) mod media;
mod msix;
pub(super) mod resources;

use super::{
    invalid,
    pack::{self, output, run},
    windows_zip::{self, COPYRIGHT, EXE, FILES, GUIDE, NOTICE, TEST},
    Channel, Result, VERSION,
};
use std::{
    env,
    ffi::OsString,
    fs,
    io::{self, Cursor, Write},
    path::{Path, PathBuf},
    process::Command,
};
use zip::{write::SimpleFileOptions, ZipWriter};

const TRIPLE: &str = "x86_64-pc-windows-gnu";

// Dependency panic locations can contain absolute Cargo registry paths too.
// A nested candidate checkout may share the enclosing project's Cargo cache.
fn build_flags(project: &Path, cargo_home: Option<&Path>) -> String {
    let root = project.ancestors().find(|p| {
        p.join("Cargo.toml").is_file() && cargo_home.is_some_and(|home| home.starts_with(p))
    }).unwrap_or(project);
    let mut flags = vec![
        "-Clink-self-contained=yes".to_owned(),
        "-Clink-arg=-Wl,--stack,16777216".to_owned(),
        format!("--remap-path-prefix={}=/snapperdrop", root.display()),
    ];
    if let Some(home) = cargo_home.filter(|home| home.is_absolute() && !home.starts_with(root)) {
        flags.push(format!("--remap-path-prefix={}=/cargo", home.display()));
    }
    flags.join("\x1f")
}

#[test]
fn release_flags_cover_separate_cargo_cache() {
    let project = Path::new(r"C:\work\app");
    let cache = Path::new(r"C:\Users\test user\.cargo");
    let flags = build_flags(project, Some(cache));
    assert!(flags.split('\x1f').any(|arg| arg == r"--remap-path-prefix=C:\work\app=/snapperdrop"));
    assert!(flags.split('\x1f').any(|arg| arg == r"--remap-path-prefix=C:\Users\test user\.cargo=/cargo"));
}

fn binary(candidate: bool) -> Result<PathBuf> {
    if !output(Command::new("rustc").arg("-vV"))?.lines().any(|l| l == format!("host: {TRIPLE}")) {
        return Err(io::Error::other("Use the Windows x64 GNU toolchain"));
    }
    let target = pack::target_directory()?;
    let home = env::var_os("CARGO_HOME").map(PathBuf::from)
        .or_else(|| env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".cargo")));
    let flags = build_flags(&env::current_dir()?, home.as_deref());
    let cargo = |args: &[&str]| {
        let mut cmd = Command::new("cargo");
        cmd.args(args)
            .env("CARGO_ENCODED_RUSTFLAGS", &flags)
            .env_remove("CARGO_BUILD_TARGET")
            .env_remove("SNAPPERDROP_CANDIDATE");
        if candidate {
            cmd.env("SNAPPERDROP_CANDIDATE", "1");
        }
        run(&mut cmd)
    };
    cargo(&["test", "--locked", "--release", "--quiet"])?;
    cargo(&["rustc", "--locked", "--release", "--bin", "snapperdrop", "--", "-Cstrip=symbols"])?;
    Ok(target.join("release/snapperdrop.exe"))
}

pub(super) fn build(store: bool, notice: &Path, args: &[OsString]) -> Result<()> {
    let candidate = notice == Path::new("--candidate");
    let (identity, signing) = match (store, args) {
        (false, []) if candidate || VERSION.contains("-preview.") => (None, None),
        (false, [opt, pin, url]) if opt == "--authenticode" && !candidate => {
            (None, Some(authenticode::Signer::new(pin, url)?))
        }
        (true, []) => (None, None),
        (true, [opt, path]) if opt == "--identity" && !candidate => {
            (Some(msix::Identity::load(Path::new(path))?), None)
        }
        _ => return Err(io::Error::other(super::USAGE)),
    };
    let notices = pack::notices(notice, TRIPLE)?;
    let notices = if candidate {
        notices
    } else {
        let rest = notices
            .strip_prefix("SnapperDrop ")
            .and_then(|s| s.split_once('\n'))
            .map_or(notices.as_str(), |(_, s)| s);
        format!("SnapperDrop {VERSION} / Windows x64\r\n{rest}")
    };
    let exe = binary(candidate)?;
    let stage = tempfile::tempdir()?;
    let root = stage.path();
    let file = root.join(EXE);
    fs::copy(exe, &file)?;
    windows_zip::verify_binary(&fs::read(&file)?)?;
    resources::verify(&file, candidate)?;
    let sysroot = output(Command::new("rustc").args(["--print", "sysroot"]))?;
    fs::copy(Path::new(sysroot.trim()).join("share/doc/rust/COPYRIGHT-library.html"), root.join(COPYRIGHT))
        .map_err(|e| io::Error::other(format!("Install rust-docs for the GNU toolchain: {e}")))?;
    fs::write(root.join(NOTICE), notices)?;
    if store {
        return msix::package(root, identity.as_ref());
    }
    if let Some(cert) = &signing {
        cert.sign(&file)?;
    }
    let status = if signing.is_some() { "Signed" } else { "Unsigned" };
    let prefix = if candidate { format!("{TEST}\r\n") } else { String::new() };
    let guide = fs::read_to_string("docs/START.txt")?;
    fs::write(root.join(GUIDE), format!("{prefix}Authenticode: {status}\r\n{guide}"))?;
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in FILES {
        zip.start_file(
            name,
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        )?;
        zip.write_all(&fs::read(root.join(name))?)?;
    }
    let data = zip.finish()?.into_inner();
    windows_zip::inspect(&data, candidate, |name, bytes| {
        if fs::read(root.join(name))? != bytes {
            return Err(invalid());
        }
        if let Some(cert) = signing.as_ref().filter(|_| name == EXE) {
            let check = tempfile::tempdir()?;
            fs::write(check.path().join(EXE), bytes)?;
            cert.verify(&check.path().join(EXE))?;
        }
        Ok(())
    })?;
    pack::publish(candidate, Channel::WINDOWS.id, "SnapperDrop-Windows-x64.zip", &data)
}
