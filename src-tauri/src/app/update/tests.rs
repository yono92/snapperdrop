use super::*;
use crate::domain::{Book, Capture, Kind, Outcome, Selection, Code, update::{Engine, Phase, Release}};
use crate::storage::Store;
use std::time::{Duration, Instant};

fn ready() -> (Engine, String) {
    let mut engine = Engine::new("0.1.0", false);
    let ticket = engine.check().unwrap();
    engine.checked(ticket, Ok(Some(Release {
        version:"0.1.1".into(), url:"https://updates.example.test/a.exe".into(),
        notes:"버전 변경".into(), published:"2026-12-30T00:00:00Z".into(), signature:"test".into()
    })));
    let id = engine.snapshot().attempt_id.unwrap();
    let transfer = engine.download(&id).unwrap();
    engine.downloaded(transfer.ticket, Ok(vec![1]));
    (engine, id)
}

#[test]
fn capture_started_and_cancelled_while_rechecking_consumes_approval() {
    let mut book = Book::<u8>::new();
    let (mut engine, id) = ready();
    let epoch = book.idle_revision().unwrap();
    let approval = engine.recheck(&id).unwrap();
    let capture = book.begin_capture(Capture::New {}, Instant::now()).unwrap();
    assert_eq!(book.reserve_install(epoch), Err(Code::Busy));
    assert!(book.abort(capture).is_some());
    assert_eq!(book.reserve_install(epoch), Err(Code::Busy));
    assert!(engine.rechecked(approval.transfer.ticket, Err(Fault::Busy)));
    assert_eq!(engine.phase(), Phase::Ready);
    assert!(engine.recheck(&id).is_err());
    assert!(!engine.rechecked(approval.transfer.ticket, Ok(())));
}

#[test]
fn one_installer_wins_and_rollback_keeps_the_book_and_previous_lease() {
    let mut book = Book::new();
    let (mut engine, id) = ready();
    book.add_fixtures(1u8, &[(40,50)]).unwrap();
    let now = Instant::now();
    let job = book.snapshot(now).jobs.remove(0);
    let single = || Selection { job_id:job.id.clone(), revision:job.revision,
        photo_ids:vec![job.photos[0].id.clone()], kind:Kind::Single };
    let (drag, _, _) = book.drag(single(), now).unwrap();
    assert!(book.idle_revision().is_err());
    assert!(book.activate_drag(drag));
    book.finish_drag(drag, Outcome::Dropped, now).unwrap();
    let epoch = book.idle_revision().unwrap();
    let approval = engine.recheck(&id).unwrap();
    for _ in 0..4 { assert!(engine.recheck(&id).is_err()); }
    assert!(book.reserve_install(epoch).is_ok());
    assert!(engine.rechecked(approval.transfer.ticket, Ok(())));
    assert!(!engine.rechecked(approval.transfer.ticket, Ok(())));
    assert!(book.begin_quit().is_err());
    assert!(book.begin_capture(Capture::New {}, now).is_err());
    assert!(book.drag(single(), now).is_err());
    assert_eq!(book.install_holds(now+Duration::from_secs(1)).unwrap()[0].1[0],Duration::from_secs(899));
    book.cancel_install();
    assert_eq!(book.snapshot(now).jobs, vec![job.clone()]);
    assert!(book.drag(single(), now).is_ok());
}

#[test]
fn failed_preparation_does_not_retire_files_or_leave_a_partial_checkpoint() {
    let root = tempfile::tempdir().unwrap();
    let store = Arc::new(Store::fixtures(root.path(), 1).unwrap());
    let records = vec![(store.clone(), vec![Duration::from_secs(90)])];
    let guards = checkpoint(&records).unwrap();
    assert!(checkpoint(&records).is_err());
    drop(guards);
    assert!(checkpoint(&records).is_ok());
    assert!(store.delivery(&[0]).is_ok());
}

#[test]
fn a_restart_is_never_a_capture_request_and_only_the_expected_build_can_report_success() {
    let marker = Restart { previous_version:"0.1.0".into(), expected_version:"0.1.1".into() };
    for (version, expected) in [("0.1.1",Phase::Updated), ("0.1.0",Phase::Failed), ("0.2.0",Phase::Failed)] {
        let mut e = Engine::new(version, false);
        assert_eq!(e.phase(), Phase::Idle);
        e.restored(&marker);
        assert_eq!(e.phase(), expected);
    }
    let mut boot = crate::domain::launch::Launch::new(Some(crate::domain::launch::Action::Capture));
    boot.suppress_startup();
    assert_eq!(boot.request(crate::domain::launch::Action::Capture), None);
    assert_eq!(boot.ready(), None);
    assert_eq!(boot.request(crate::domain::launch::Action::Capture), Some(crate::domain::launch::Action::Capture));
}
