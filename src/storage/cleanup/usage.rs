//! A cleanup receipt only authorizes expired, previously observed PNGs.
use super::*;
#[derive(Default, Clone)]
pub(crate) struct Usage {
    pub saved: Option<u64>,
    pub free: Option<u64>,
    pub protected: u64,
    pub eligible: u64,
    pub partial: bool,
    approved: Vec<(PathBuf, usize, Stamp)>,
}
fn expired(session: &Session, i: usize, now: u64) -> Option<Stamp> {
    let holds = session.dir.join(HOLDS);
    let proof = session.proof(i);
    if !session.valid() || regular(&holds)?.len() > 256 || regular(&proof)?.len() > 512 {
        return None;
    }
    let dates: [u64; LIMIT] = serde_json::from_slice(&fs::read(holds).ok()?).ok()?;
    if dates[i] > now {
        return None;
    }
    let stamp: Stamp = serde_json::from_slice(&fs::read(proof).ok()?).ok()?;
    stamp.matches(&session.path(i)).then_some(stamp)
}
impl Usage {
    pub fn scan(root: &Path, settings: Option<&Path>) -> Self {
        let mut report = Self::default();
        if let Some(parent) = settings.and_then(Path::parent) {
            let dir = parent.join("Captures");
            report.free = super::super::video::free_bytes(if directory(&dir) { &dir } else { parent });
            report.saved = match fs::symlink_metadata(&dir) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Some(0),
                Ok(_) if directory(&dir) => fs::read_dir(dir).ok().and_then(|mut entries| {
                    entries.try_fold(0u64, |total, e| {
                        let p = e.ok()?.path();
                        if !matches!(
                            p.extension().and_then(|s| s.to_str()),
                            Some("png" | "mp4" | "webm" | "gif")
                        ) {
                            return Some(total);
                        }
                        total.checked_add(regular(&p)?.len())
                    })
                }),
                _ => None,
            };
        }
        if !directory(root) {
            report.partial = root.try_exists().unwrap_or(true);
            return report;
        }
        let now = now_secs();
        let Ok(entries) = fs::read_dir(root) else {
            report.partial = true;
            return report;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                report.partial = true;
                continue;
            };
            let dir = entry.path();
            let Some(key) = session_key(&dir) else { continue };
            if !directory(&dir) {
                report.partial = true;
                continue;
            }
            let unlocked = unlocked(dir.clone());
            for i in 0..LIMIT {
                let file = dir.join(format!("SnapperDrop-{key}-{:02}.png", i + 1));
                let Some(data) = regular(&file) else {
                    report.partial |= file.try_exists().unwrap_or(true);
                    continue;
                };
                if let Some(stamp) = unlocked.as_ref().and_then(|s| expired(s, i, now)) {
                    report.eligible = report.eligible.saturating_add(stamp.len);
                    report.approved.push((dir.clone(), i, stamp));
                } else {
                    report.protected = report.protected.saturating_add(data.len());
                }
            }
        }
        report
    }
    pub fn apply(&self, root: &Path) -> (u64, usize) {
        let mut freed = 0u64;
        let mut skipped = 0;
        for (dir, i, stamp) in &self.approved {
            let removed = (|| {
                if dir.parent() != Some(root) || !directory(root) {
                    return None;
                }
                let session = unlocked(dir.clone())?;
                if expired(&session, *i, now_secs())? != *stamp {
                    return None;
                }
                session.remove_png(*i);
                matches!(fs::symlink_metadata(session.path(*i)),Err(e) if e.kind()==io::ErrorKind::NotFound)
                    .then_some(())
            })();
            if removed.is_some() {
                freed = freed.saturating_add(stamp.len)
            } else {
                skipped += 1
            }
        }
        (freed, skipped)
    }
}
#[test]
fn preview_protects_active_held_replaced_and_new_files() {
    let root = tempfile::tempdir().unwrap();
    let make = || {
        let session = Session::create(root.path()).unwrap();
        for i in 0..3 {
            let mut temp = stage(&session.path(i)).unwrap();
            temp.write_all(b"image").unwrap();
            session.commit(i, temp).unwrap();
        }
        let mut limits = [0; LIMIT];
        limits[1] = now_secs() + 900;
        session.write_holds(limits).unwrap();
        session
    };
    let a = make();
    let held = a.path(1);
    let replaced = a.path(2);
    assert_eq!(Usage::scan(root.path(), None).protected, 15);
    drop(a);
    let snapshot = Usage::scan(root.path(), None);
    assert_eq!(snapshot.eligible, 10);
    fs::write(&replaced, b"new file").unwrap();
    let b = make();
    let other = b.path(0);
    drop(b);
    assert_eq!(snapshot.apply(root.path()), (5, 1));
    assert_eq!(snapshot.apply(root.path()).0, 0);
    assert_eq!(fs::read(replaced).unwrap(), b"new file");
    assert!(other.exists() && held.exists());
}
