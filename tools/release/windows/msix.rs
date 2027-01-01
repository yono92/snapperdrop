use super::{invalid, pack, run, Result, COPYRIGHT, EXE, NOTICE};
use roxmltree::Document;
use serde::Deserialize;
use std::{fs, io, path::Path, process::Command};

const MANIFEST: &str = include_str!("../../../packaging/windows/AppxManifest.xml");
const PAYLOAD: &[&str] =
    &[EXE, NOTICE, COPYRIGHT, "Assets/Logo44.png", "Assets/Logo50.png", "Assets/Logo150.png"];

#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub(super) struct Identity {
    name: String,
    publisher: String,
    publisher_display_name: String,
    version: String,
    #[serde(default)]
    include_startup_task: bool,
}

impl Identity {
    pub(super) fn load(file: &Path) -> Result<Self> {
        let text = fs::read_to_string(file)?;
        let id: Self = serde_json::from_str(text.trim_start_matches('\u{feff}'))?;
        id.validate()?;
        Ok(id)
    }

    fn validate(&self) -> Result<()> {
        let parts: Vec<_> = self.version.split('.').collect();
        if !(3..=50).contains(&self.name.len())
            || !self.name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.'))
            || self.name.eq_ignore_ascii_case("SnapperDrop.LocalTest")
            || !self.publisher.strip_prefix("CN=").is_some_and(|v| !v.trim().is_empty())
            || self.publisher.eq_ignore_ascii_case("CN=SnapperDrop Local Test")
            || self.publisher_display_name.trim().is_empty()
            || self.publisher.chars().chain(self.publisher_display_name.chars()).any(char::is_control)
            || parts.len() != 4
            || parts[0] == "0"
            || parts[3] != "0"
            || parts.iter().any(|s| !s.parse::<u16>().is_ok_and(|n| n.to_string() == *s))
        {
            return Err(io::Error::other("Invalid Partner Center identity or Store version"));
        }
        Ok(())
    }
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn manifest(id: Option<&Identity>) -> Result<String> {
    let Some(id) = id else {
        return Ok(MANIFEST.to_owned());
    };
    id.validate()?;
    let template = Document::parse(MANIFEST).map_err(|_| invalid())?;
    let range = |name: &str| {
        template.descendants().find(|n| n.has_tag_name(name)).map(|n| n.range()).ok_or_else(invalid)
    };
    // Change only the trusted template nodes. Do not interpolate a value into a second replacement.
    let mut xml = MANIFEST.to_owned();
    let extension = template.descendants().find(|n| n.has_tag_name("Extensions")).ok_or_else(invalid)?;
    if extension.children().filter(|n| n.is_element()).count() != 1
        || extension.first_element_child().and_then(|n| n.attribute("Category"))
            != Some("windows.startupTask")
    {
        return Err(invalid());
    }
    if !id.include_startup_task {
        xml.replace_range(extension.range(), "");
    }
    xml.replace_range(
        range("PublisherDisplayName")?,
        &format!("<PublisherDisplayName>{}</PublisherDisplayName>", escape(&id.publisher_display_name)),
    );
    xml.replace_range(
        range("Identity")?,
        &format!(
            r#"<Identity Name="{}" Publisher="{}" Version="{}" ProcessorArchitecture="x64"/>"#,
            id.name,
            escape(&id.publisher),
            id.version
        ),
    );
    Ok(xml)
}

fn verify(xml: &str, expected: Option<&Identity>) -> Result<()> {
    let doc = Document::parse(xml).map_err(|_| invalid())?;
    let one = |name: &str| {
        let mut iter = doc.descendants().filter(|n| n.has_tag_name(name));
        let node = iter.next().ok_or_else(invalid)?;
        if iter.next().is_some() {
            return Err(invalid());
        }
        Ok(node)
    };
    let local = Identity {
        name: "SnapperDrop.LocalTest".into(),
        publisher: "CN=SnapperDrop Local Test".into(),
        version: "1.0.0.0".into(),
        publisher_display_name: "Local packaging test".into(),
        include_startup_task: true,
    };
    let id = expected.unwrap_or(&local);
    let node = one("Identity")?;
    if node.attribute("Name") != Some(id.name.as_str())
        || node.attribute("Publisher") != Some(id.publisher.as_str())
        || node.attribute("Version") != Some(id.version.as_str())
        || node.attribute("ProcessorArchitecture") != Some("x64")
        || one("PublisherDisplayName")?.text() != Some(id.publisher_display_name.as_str())
        || one("Application")?.attribute("Executable") != Some(EXE)
    {
        return Err(io::Error::other("Unexpected MSIX identity or executable"));
    }
    if id.include_startup_task {
        let task = one("StartupTask")?;
        let extension = one("Extension")?;
        if task.attribute("TaskId") != Some("SnapperDrop.Startup")
            || task.attribute("Enabled") != Some("false")
            || task.parent_element() != Some(extension)
            || extension.attribute("Category") != Some("windows.startupTask")
            || extension.attribute("Executable") != Some(EXE)
            || extension.attribute("EntryPoint") != Some("Windows.FullTrustApplication")
            || extension.parent_element() != Some(one("Extensions")?)
            || one("Extensions")?.parent_element() != Some(one("Application")?)
        {
            return Err(invalid());
        }
    } else if doc
        .descendants()
        .any(|n| n.has_tag_name("StartupTask") || n.attribute("Category") == Some("windows.startupTask"))
    {
        return Err(io::Error::other("Unexpected startup task in this Store package"));
    }
    Ok(())
}

pub(super) fn package(stage: &Path, identity: Option<&Identity>) -> Result<()> {
    package_files(stage, identity, false)
}

pub(super) fn media_candidate(stage: &Path) -> Result<()> {
    package_files(stage, None, true)
}

pub(super) fn package_files(stage: &Path, identity: Option<&Identity>, media: bool) -> Result<()> {
    if media && identity.is_some() {
        return Err(io::Error::other("Media builds must use a local test identity"));
    }
    let mut files = PAYLOAD.to_vec();
    if media {
        files.extend_from_slice(super::media::EXTRAS);
    }
    let xml = manifest(identity)?;
    verify(&xml, identity)?;
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("source");
    let check = dir.path().join("unpacked");
    fs::create_dir_all(root.join("Assets"))?;
    for &name in &files {
        let base = if name.starts_with("Assets/") { Path::new("packaging/windows") } else { stage };
        fs::copy(base.join(name), root.join(name))?;
    }
    fs::write(root.join("AppxManifest.xml"), xml)?;
    let (folder, filename) = if media {
        ("windows-media-localtest-x64", "SnapperDrop-Media-LocalTest-x64.msix")
    } else if identity.is_some() {
        ("windows-store-x64", "SnapperDrop-Store-x64.msix")
    } else {
        ("windows-localtest-x64", "SnapperDrop-LocalTest-x64.msix")
    };
    let path = dir.path().join(filename);
    run(Command::new("makeappx.exe").args(["pack", "/d"]).arg(&root).arg("/p").arg(&path).arg("/o"))?;
    run(Command::new("makeappx.exe").args(["unpack", "/p"]).arg(&path).arg("/d").arg(&check).arg("/o"))?;
    verify(&fs::read_to_string(check.join("AppxManifest.xml"))?, identity)?;
    for &name in &files {
        if fs::read(root.join(name))? != fs::read(check.join(name))? {
            return Err(io::Error::other(format!("MSIX payload mismatch for {name}")));
        }
    }
    if identity.is_none() {
        eprintln!("Local test identity only. Do not submit this package.");
    }
    pack::publish(identity.is_none(), folder, filename, &fs::read(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Identity {
        Identity {
            name: "Example.SnapperDrop".into(),
            publisher: "CN=Test & \"Example\"".into(),
            publisher_display_name: "검증 <Example> & Co".into(),
            version: "1.2.3.0".into(),
            include_startup_task: false,
        }
    }

    #[test]
    fn local_test_has_one_disabled_task_and_store_requires_an_explicit_opt_in() {
        verify(MANIFEST, None).unwrap();
        assert!(verify(&MANIFEST.replace("Enabled=\"false\"", "Enabled=\"true\""), None).is_err());
        let id = sample();
        let xml = manifest(Some(&id)).unwrap();
        verify(&xml, Some(&id)).unwrap();
        assert!(!xml.contains("StartupTask"));
        assert!(verify(&xml.replace("1.2.3.0", "1.2.4.0"), Some(&id)).is_err());
        let opted_in = Identity { include_startup_task: true, ..sample() };
        let with_task = manifest(Some(&opted_in)).unwrap();
        verify(&with_task, Some(&opted_in)).unwrap();
        assert!(verify(&with_task, Some(&id)).is_err());
        assert!(verify(&xml, Some(&opted_in)).is_err());
        for (key, bad) in [
            ("Enabled=\"false\"", "Enabled=\"true\""),
            ("SnapperDrop.Startup", "Other.Startup"),
            ("Windows.FullTrustApplication", "Other.Application"),
        ] {
            assert!(verify(&with_task.replace(key, bad), Some(&opted_in)).is_err());
        }
    }

    #[test]
    fn rejects_invalid_store_ids_and_versions() {
        for value in ["0.1.0.0", "1.2.3.4", "1.2.65536.0", "1.2.3", "1.2.3.0.0", "1.2.00.0"] {
            assert!(manifest(Some(&Identity { version: value.into(), ..sample() })).is_err());
        }
        for name in ["SnapperDrop.LocalTest", "wrong/path", "<xml>", ""] {
            assert!(manifest(Some(&Identity { name: name.into(), ..sample() })).is_err());
        }
    }
}
