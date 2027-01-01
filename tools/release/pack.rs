#[cfg(unix)]
use super::Channel;
use super::{archive, invalid, Result, VERSION};
#[cfg(unix)]
use std::{env, io::Write};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

pub(super) fn run(cmd: &mut Command) -> Result<()> {
    if cmd.status()?.success() {
        Ok(())
    } else {
        Err(io::Error::other("Release command failed"))
    }
}

pub(super) fn output(cmd: &mut Command) -> Result<String> {
    let value = cmd.output()?;
    if !value.status.success() {
        return Err(io::Error::other("Cargo metadata or tree failed"));
    }
    String::from_utf8(value.stdout).map_err(|_| invalid())
}

pub(super) fn notices(path: &Path, triple: &str) -> Result<String> {
    let tree = output(Command::new("cargo").args([
        "tree",
        "--locked",
        "--target",
        triple,
        "--prefix",
        "none",
        "--edges",
        "normal,build",
        "--format",
        "{p}",
    ]))?;
    let mut urls = std::collections::BTreeSet::new();
    for line in tree.lines() {
        let mut fields = line.split_whitespace();
        let name = fields.next().ok_or_else(invalid)?;
        if name != "snapperdrop" {
            let version = fields.next().and_then(|s| s.strip_prefix('v')).ok_or_else(invalid)?;
            urls.insert(format!("https://crates.io/crates/{name}/{version}"));
        }
    }
    if urls.is_empty() {
        return Err(invalid());
    }
    if path == Path::new("--candidate") {
        return Ok(format!(
            "Internal test build. Review required before distribution.\n{}\n",
            urls.into_iter().collect::<Vec<_>>().join("\n")
        ));
    }
    let text = fs::read_to_string(path)?.trim_start_matches('\u{feff}').to_owned();
    if text.starts_with("Internal test build.")
        || urls.iter().any(|url| !text.lines().any(|line| line.trim() == url))
    {
        return Err(io::Error::other("Reviewed notices must cover the full target dependency list"));
    }
    Ok(text)
}

pub(super) fn target_directory() -> Result<PathBuf> {
    let metadata: serde_json::Value = serde_json::from_str(&output(Command::new("cargo").args([
        "metadata",
        "--no-deps",
        "--format-version",
        "1",
        "--locked",
    ]))?)?;
    let target = PathBuf::from(metadata["target_directory"].as_str().ok_or_else(invalid)?);
    if metadata["packages"][0]["name"] != "snapperdrop" || metadata["packages"][0]["version"] != VERSION {
        return Err(io::Error::other("Rebuild the release tool from the current checkout"));
    }
    Ok(target)
}

pub(super) fn publish(candidate: bool, folder: &str, filename: &str, data: &[u8]) -> Result<()> {
    let base = Path::new("artifacts").join(if candidate { "candidates" } else { "release" }).join(VERSION);
    fs::create_dir_all(&base)?;
    let out = base.join(folder);
    if out.try_exists()? {
        return Err(io::Error::other(format!("Output already exists: {}", out.display())));
    }
    let stage = tempfile::tempdir_in(&base)?;
    fs::write(stage.path().join(filename), data)?;
    let hash = archive::digest(data);
    fs::write(stage.path().join("SHA256SUMS.txt"), format!("{hash}  {filename}\n"))?;
    fs::rename(stage.path(), &out)?;
    println!("{}  {}", hash, out.join(filename).display());
    Ok(())
}

#[cfg(unix)]
pub(super) fn build(channel: Channel, notice: &Path) -> Result<()> {
    let triple = match channel {
        Channel::LINUX if cfg!(target_os = "linux") => "x86_64-unknown-linux-gnu",
        Channel::MAC_ARM if cfg!(target_os = "macos") => "aarch64-apple-darwin",
        Channel::MAC_INTEL if cfg!(target_os = "macos") => "x86_64-apple-darwin",
        _ => return Err(invalid()),
    };
    let candidate = notice == Path::new("--candidate");
    let notices = notices(notice, triple)?;
    let mut target = target_directory()?;
    let mut cargo = Command::new("cargo");
    cargo
        .args(["build", "--locked", "--release", "--bin", "snapperdrop"])
        .env("CARGO_PROFILE_RELEASE_STRIP", "symbols");
    if channel != Channel::native() {
        cargo.args(["--target", triple]);
        target.push(triple);
    }
    run(&mut cargo)?;
    let binary = target.join("release/snapperdrop");
    let dir = tempfile::tempdir()?;
    let root = dir.path().join(archive::root(channel));
    let files = archive::files(channel);
    for item in files {
        fs::create_dir_all(root.join(item).parent().ok_or_else(invalid)?)?;
    }
    let version = if candidate { "candidate" } else { VERSION };
    fs::copy(binary, root.join(files[0]))?;
    fs::write(root.join(files[1]), channel.marker(version))?;
    fs::write(root.join(files[2]), notices)?;
    let path = dir.path().join(format!("{}.zip", channel.stem));
    if channel == Channel::LINUX {
        fs::copy(Path::new("packaging/linux").join(files[3]), root.join(files[3]))?;
        fs::copy("icons/128x128.png", root.join(files[4]))?;
        linux(&root, &path)?;
    } else {
        macos(&root, &path, candidate)?;
    }
    let data = fs::read(&path)?;
    let exe = archive::inspect(channel, version, &data, |_, _| Ok(()))?;
    if exe != archive::digest(&fs::read(root.join(files[0]))?) {
        return Err(invalid());
    }
    publish(candidate, channel.id, &format!("{}.zip", channel.stem), &data)
}

#[cfg(unix)]
fn linux(root: &Path, dest: &Path) -> Result<()> {
    use zip::{write::SimpleFileOptions, ZipWriter};
    let mut zip = ZipWriter::new(fs::File::create_new(dest)?);
    zip.add_directory("SnapperDrop/", SimpleFileOptions::default().unix_permissions(0o755))?;
    for name in archive::files(Channel::LINUX) {
        let mode = if *name == "snapperdrop" { 0o755 } else { 0o644 };
        zip.start_file(format!("SnapperDrop/{name}"), SimpleFileOptions::default().unix_permissions(mode))?;
        zip.write_all(&fs::read(root.join(name))?)?;
    }
    zip.finish()?.sync_all()
}

#[cfg(any(unix, test))]
fn verify_notarization(report: &[u8]) -> Result<()> {
    let report: serde_json::Value = serde_json::from_slice(report).map_err(|_| invalid())?;
    if report.get("status").and_then(|s| s.as_str()) != Some("Accepted") {
        return Err(io::Error::other("Apple did not accept this submission. Check the notarytool log."));
    }
    Ok(())
}

#[test]
fn notarization_requires_an_explicit_acceptance() {
    assert!(verify_notarization(br#"{"status":"Accepted","message":"done"}"#).is_ok());
    for report in [r#"{"status":"Invalid"}"#, r#"{"status":"In Progress"}"#, r#"{"message":"Accepted"}"#, ""] {
        assert!(verify_notarization(report.as_bytes()).is_err());
    }
}

#[cfg(unix)]
fn macos(root: &Path, dest: &Path, candidate: bool) -> Result<()> {
    let icon = include_bytes!("../../icons/128x128.png");
    let mut icns = fs::File::create_new(root.join("Contents/Resources/SnapperDrop.icns"))?;
    icns.write_all(b"icns")?;
    icns.write_all(&(16 + icon.len() as u32).to_be_bytes())?;
    icns.write_all(b"ic07")?;
    icns.write_all(&(8 + icon.len() as u32).to_be_bytes())?;
    icns.write_all(icon)?;
    drop(icns);
    let core = VERSION.split('-').next().unwrap();
    let revision = env!("CARGO_PKG_VERSION_PRE").strip_prefix("preview.").unwrap_or("999");
    let build = format!(
        "{}.{}.{}",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH").parse::<u32>().map_err(|_| invalid())? * 1000
            + revision.parse::<u32>().map_err(|_| invalid())?
    );
    fs::write(
        root.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>SnapperDrop</string>
<key>NSMicrophoneUsageDescription</key><string>Record the microphone only when you select it for a screen recording.</string>
<key>CFBundleDisplayName</key><string>SnapperDrop</string>
<key>CFBundleIdentifier</key><string>io.github.yono92.SnapperDrop</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleExecutable</key><string>SnapperDrop</string>
<key>CFBundleIconFile</key><string>SnapperDrop.icns</string>
<key>CFBundleShortVersionString</key><string>{core}</string>
<key>CFBundleVersion</key><string>{build}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>"#
        ),
    )?;
    let mut sign = Command::new("/usr/bin/codesign");
    sign.arg("--force");
    if candidate {
        sign.args(["--sign", "-"]);
    } else {
        let id = env::var_os("SNAPPERDROP_APPLE_IDENTITY").ok_or_else(invalid)?;
        sign.args(["--options", "runtime", "--timestamp", "--sign"]).arg(id);
    }
    run(sign.arg(root))?;
    let compress = |file: &Path| {
        run(Command::new("/usr/bin/ditto")
            .args(["-c", "-k", "--sequesterRsrc", "--keepParent"])
            .arg(root)
            .arg(file))
    };
    if !candidate {
        let profile = env::var_os("SNAPPERDROP_NOTARY_PROFILE").ok_or_else(invalid)?;
        run(Command::new("/usr/bin/codesign").args(["--verify", "--strict", "--deep"]).arg(root))?;
        let upload = dest.with_extension("notary.zip");
        compress(&upload)?;
        let submission = Command::new("/usr/bin/xcrun")
            .args(["notarytool", "submit"])
            .arg(upload)
            .arg("--keychain-profile")
            .arg(profile)
            .args(["--wait", "--output-format", "json"])
            .stderr(std::process::Stdio::inherit())
            .output()?;
        if !submission.status.success() {
            return Err(io::Error::other("notarytool submit failed"));
        }
        verify_notarization(&submission.stdout)?;
        for action in ["staple", "validate"] {
            run(Command::new("/usr/bin/xcrun").args(["stapler", action]).arg(root))?;
        }
        run(Command::new("/usr/sbin/spctl").args(["--assess", "--type", "execute"]).arg(root))?;
    }
    run(Command::new("/usr/bin/codesign").args(["--verify", "--strict", "--deep"]).arg(root))?;
    compress(dest)
}
