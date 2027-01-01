use super::*;

fn fake(root: &Path, v: &str) {
    fs::create_dir(root).unwrap();
    for name in archive::files(CHANNEL) {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"fixture").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        for p in path.parent().unwrap().ancestors() {
            fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
            if p == root {
                break;
            }
        }
    }
    fs::write(root.join(archive::files(CHANNEL)[1]), CHANNEL.marker(v)).unwrap();
    fs::set_permissions(executable(root), fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn only_the_exact_distribution_can_be_retired() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(archive::root(CHANNEL));
    fake(&root, VERSION);
    validate(&root, VERSION).unwrap();
    assert!(validate(&root, "9.9.9").is_err());
    fs::write(root.join("personal.png"), b"keep").unwrap();
    assert!(validate(&root, VERSION).is_err());
    fs::remove_file(root.join("personal.png")).unwrap();
    fs::remove_file(executable(&root)).unwrap();
    std::os::unix::fs::symlink(root.join(archive::files(CHANNEL)[1]), executable(&root)).unwrap();
    assert!(validate(&root, VERSION).is_err());
}

#[test]
fn atomic_exchange_restores_previous_bundle_after_failed_start() {
    for fail in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join(archive::root(CHANNEL));
        fake(&root, VERSION);
        let stage = tempfile::tempdir_in(dir.path()).unwrap();
        fake(&stage.path().join(archive::root(CHANNEL)), "1.2.3");
        let result = replace(&root, stage, || {
            validate(&root, "1.2.3").unwrap();
            if fail {
                Err(invalid())
            } else {
                Ok(())
            }
        });
        assert_eq!(result.is_err(), fail);
        validate(&root, if fail { VERSION } else { "1.2.3" }).unwrap();
    }
}

#[test]
fn child_must_acknowledge_its_first_window() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join(archive::root(CHANNEL));
    fake(&root, VERSION);
    fs::write(executable(&root), "#!/bin/sh\nexit 1\n").unwrap();
    assert!(start(&root, false).is_err());
    fs::write(executable(&root), "#!/bin/sh\necho SnapperDrop-ready\nsleep 1\n").unwrap();
    start(&root, false).unwrap();
}
