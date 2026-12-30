use super::*;

fn engine() -> Engine { Engine::new("0.1.9", false) }
pub(super) fn release() -> Release {
    Release { version:"0.1.10".into(), notes:"새 경계".into(), signature:"signature".into(),
        url:"https://updates.example.test/demo/app".into(), published:"2026-12-30T00:00:00Z".into() }
}

#[test]
fn compare_three_numbers_and_reject_alternate_versions() {
    assert_eq!(is_newer("0.1.9", "0.1.10"), Ok(true));
    for value in ["0.1.8", "0.1.9", "0.2.0-beta.1", "0.9.0+test"] {
        assert_eq!(is_newer("0.1.9", value), Ok(false));
    }
    for value in ["0.1.010", "0.2", "v0.1.10", "0.1.999999"] {
        assert_eq!(is_newer("0.1.9", value), Err(Fault::InvalidRelease));
    }
}

#[test]
fn stale_checks_cannot_replace_a_new_offer_or_restart_a_download() {
    let mut e = engine();
    let first = e.check().unwrap();
    assert_eq!(e.check(), None);
    e.checked(first, Err(Fault::Network));
    let second = e.check().unwrap();
    assert!(!e.checked(first, Ok(None)));
    assert!(e.checked(second, Ok(Some(release()))));
    let id = e.snapshot().attempt_id.unwrap();
    let download = e.download(&id).unwrap();
    assert!(e.check().is_none());
    assert_eq!(e.download(&id).err(), Some(Fault::Busy));
    assert!(e.progress(download.ticket, 3, Some(5)));
    assert!(!e.progress(download.ticket, 2, Some(5)));
    assert!(!e.progress(download.ticket, 6, Some(5)));
    e.cancel(&id).unwrap();
    assert!(!e.downloaded(download.ticket, Ok(vec![1; 5])));
    assert_eq!(e.download(&id).err(), Some(Fault::StaleAttempt));
    let state = e.snapshot();
    assert_ne!(state.attempt_id.as_deref(), Some(id.as_str()));
    assert_eq!((state.received_bytes, state.total_bytes), (0, None));
    assert_eq!(state.phase, Phase::Available);
    assert!(e.bytes.is_none());
}

#[test]
fn delay_drops_bytes_changes_id_and_never_installs() {
    let mut e = engine();
    let t = e.check().unwrap();
    e.checked(t, Ok(Some(release())));
    let id = e.snapshot().attempt_id.unwrap();
    let d = e.download(&id).unwrap();
    assert!(e.downloaded(d.ticket, Ok(vec![1, 2, 3])));
    assert_eq!(e.snapshot().phase, Phase::Ready);
    e.cancel(&id).unwrap();
    assert_eq!(e.snapshot().phase, Phase::Available);
    assert!(e.bytes.is_none());
    assert!(e.recheck(&id).is_err());
}

#[test]
fn status_never_contains_the_private_release_record() {
    let mut e = engine();
    let t = e.check().unwrap();
    e.checked(t, Ok(Some(release())));
    let value = serde_json::to_string(&e.snapshot()).unwrap();
    for field in ["https:", "signature", "published", "target", "path", "token"] {
        assert!(!value.contains(field));
    }
    let check = e.check().unwrap();
    e.checked(check, Ok(None));
    assert_eq!(e.snapshot().phase, Phase::Current);
    assert!(e.snapshot().attempt_id.is_none());
    assert!(e.snapshot().next_version.is_none());
}
