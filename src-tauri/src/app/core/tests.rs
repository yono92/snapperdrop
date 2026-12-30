use super::*;
use crate::domain::{lease::GRACE, Kind, Outcome};

fn request(indices: &[usize], kind: Kind) -> Selection {
    Selection {
        job_id: "fixture".into(),
        revision: 1,
        kind,
        photo_ids: indices.iter().map(|i| format!("sample-{i}")).collect(),
    }
}

fn samples(root: &Path) -> Library {
    let mut book = Library::new();
    let files = Arc::new(Store::fixtures(root, 3).unwrap());
    book.add_fixtures(files.clone(), &files.dimensions()).unwrap();
    book
}

#[test]
fn both_hosts_share_validation_and_only_one_attempt_can_finish() {
    let root = tempfile::tempdir().unwrap();
    let mut book = samples(root.path());
    let now = Instant::now();
    for bad in [
        request(&[0, 2], Kind::Bundle),
        request(&[2, 1, 0], Kind::Bundle),
        request(&[0, 0, 2], Kind::Bundle),
        request(&[1, 2], Kind::Single),
    ] {
        assert!(matches!(Transfer::reserve(&mut book, bad, now), Err(Code::InvalidSelection)));
        assert!(book.idle().is_ok());
    }
    let one = Transfer::reserve(&mut book, request(&[1], Kind::Single), now).unwrap();
    let id = one.id;
    let (paths, _) = one.delivery().unwrap();
    assert_eq!(paths.len(), 1);
    assert_eq!(std::fs::read(&paths[0]).unwrap(), include_bytes!("../../../../tests/fixtures/SnapperDrop-test-02.png"));
    assert!(book.activate_drag(id));
    assert!(!book.activate_drag(id));
    assert!(book.finish_drag(id, Outcome::Dropped, now).is_some());
    let all = Transfer::reserve(&mut book, request(&[0,1,2], Kind::Bundle), now).unwrap();
    let retry = all.id;
    let (bundle, _) = all.delivery().unwrap();
    assert_eq!(bundle.len(), 3);
    assert_eq!(bundle[1], paths[0]);
    assert!(book.activate_drag(retry));
    assert!(book.finish_drag(id, Outcome::Failed, now).is_none());
    assert_eq!(book.idle(), Err(Code::Busy));
    assert!(book.finish_drag(retry, Outcome::Cancelled, now).is_some());
    assert!(book.finish_drag(retry, Outcome::Dropped, now).is_none());
    let retired = book.close(now);
    assert_eq!(retired[0].1, [Duration::ZERO, GRACE, Duration::ZERO]);
    release(root.path(), retired, now);
    assert!(paths[0].exists());
    assert!(!bundle[0].exists());
    assert!(!bundle[2].exists());
}

#[test]
fn edited_and_combined_transfers_expose_only_the_current_generation() {
    use crate::domain::{
        composition::{Draft, Layout, Mark, Tool},
        DragTarget,
    };

    for layout in [Layout::Single, Layout::Horizontal, Layout::Vertical] {
        let root = tempfile::tempdir().unwrap();
        let mut book = samples(root.path());
        let now = Instant::now();
        let original = book.snapshot(now).jobs.remove(0);
        let target = if layout == Layout::Single {
            DragTarget::Photo(1)
        } else {
            DragTarget::Bundle
        };
        let selected = target.selection(&original).unwrap();
        let draft = Draft {
            job_id: selected.job_id,
            revision: selected.revision,
            layout,
            photo_ids: selected.photo_ids,
            marks: vec![Mark { kind: Tool::Mask, x1: 0, y1: 0, x2: 10, y2: 10 }],
        };
        let (ticket, source, plan) = book.compose(draft, now).unwrap();
        let result = Arc::new(source.composed(root.path(), &plan).unwrap());
        book.commit_composition(ticket, result, now).unwrap();
        let edited = book.snapshot(now).jobs.remove(0);
        assert_eq!(edited.expires_at, original.expires_at);
        assert!(DragTarget::Bundle.selection(&edited).is_err());
        assert!(Transfer::reserve(&mut book, target.selection(&original).unwrap(), now).is_err());

        let send = DragTarget::Photo(0).selection(&edited).unwrap();
        let transfer = Transfer::reserve(&mut book, send, now).unwrap();
        let id = transfer.id;
        let (paths, _) = transfer.delivery().unwrap();
        assert_eq!(paths.len(), 1);
        let bytes = std::fs::read(&paths[0]).unwrap();
        let pixels = image::load_from_memory(&bytes).unwrap().into_rgba8();
        assert_eq!(pixels.dimensions(), (plan.width, plan.height));
        assert_eq!(pixels.get_pixel(4, 4).0, [23, 37, 43, 255]);
        assert!(book.activate_drag(id));
        assert!(book.restore_source(&edited.id, edited.revision, now).is_err());
        book.finish_drag(id, Outcome::Dropped, now).unwrap();
        book.restore_source(&edited.id, edited.revision, now).unwrap();
        let stale = DragTarget::Photo(0).selection(&edited).unwrap();
        assert!(Transfer::reserve(&mut book, stale, now).is_err());
        let restored = book.snapshot(now).jobs.remove(0);
        assert_eq!(restored.photos, original.photos);
        let all = DragTarget::Bundle.selection(&restored).unwrap();
        let retry = Transfer::reserve(&mut book, all, now).unwrap();
        let retry_id = retry.id;
        let (originals, _) = retry.delivery().unwrap();
        assert_eq!(originals.len(), 3);
        assert!(!originals.contains(&paths[0]));
        assert_eq!(std::fs::read(&originals[1]).unwrap(), include_bytes!("../../../../tests/fixtures/SnapperDrop-test-02.png"));
        book.finish_drag(retry_id, Outcome::Failed, now).unwrap();
        release(root.path(), book.close(now), now);
        assert_eq!(std::fs::read(&paths[0]).unwrap(), bytes);
    }
}

#[test]
fn missing_member_aborts_whole_delivery_and_allows_retry() {
    let root = tempfile::tempdir().unwrap();
    let mut book = samples(root.path());
    let now = Instant::now();
    let transfer = Transfer::reserve(&mut book, request(&[0,1,2], Kind::Bundle), now).unwrap();
    let id = transfer.id;
    let (paths, _) = transfer.files.delivery(&[2]).unwrap();
    std::fs::remove_file(&paths[0]).unwrap();
    assert_eq!(transfer.delivery(), Err(Code::FileUnavailable));
    assert!(book.finish_drag(id, Outcome::Failed, now).is_some());
    let retry = Transfer::reserve(&mut book, request(&[0], Kind::Single), now).unwrap();
    let id = retry.id;
    assert!(retry.delivery().is_ok());
    assert!(book.finish_drag(id, Outcome::Failed, now).is_some());
    assert!(book.close(now)[0].1.iter().all(Duration::is_zero));
}
