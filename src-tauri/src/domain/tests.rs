use super::*;

fn new_photo(b: &mut Book<u32>, n: u32, at: Instant) -> u64 {
    let id = b.begin_capture(Capture::New {}, at).unwrap();
    assert_eq!(b.prepare_capture(id, at), Ok(None));
    b.commit_capture(id, n, (32, 48), at).unwrap()
}

fn active(b: &Book<u32>, at: Instant) -> Job {
    let s = b.snapshot(at);
    s.jobs.into_iter().find(|j| Some(&j.id) == s.active_job_id.as_ref()).unwrap()
}

fn append(b: &mut Book<u32>, n: u32, at: Instant) {
    let j = active(b, at);
    let id = b.begin_capture(Capture::Append { job_id: j.id, revision: j.revision }, at).unwrap();
    assert!(b.prepare_capture(id, at).unwrap().is_some());
    b.commit_capture(id, n, (12, 24), at).unwrap();
}

fn selection(j: &Job, indices: &[usize], kind: Kind) -> Selection {
    Selection {
        job_id: j.id.clone(),
        revision: j.revision,
        kind,
        photo_ids: indices.iter().map(|&i| j.photos[i].id.clone()).collect(),
    }
}

#[test]
fn card_input_and_deserialized_selection_have_identical_drag_transitions() {
    let now = Instant::now();
    let run = |from_ipc: bool| {
        let mut book = Book::new();
        book.add_fixtures(7u32, &[(32, 24); 3]).unwrap();
        let job = active(&book, now);
        let mut trace = vec![];
        for (target, kind, ids, outcome) in [
            (DragTarget::Photo(1), "single", vec!["sample-1"], Outcome::Dropped),
            (DragTarget::Bundle, "bundle", vec!["sample-0", "sample-1", "sample-2"], Outcome::Cancelled),
        ] {
            let request = if from_ipc {
                serde_json::from_value(serde_json::json!({
                    "jobId": "fixture", "revision": 1, "kind": kind, "photoIds": ids
                })).unwrap()
            } else {
                target.selection(&job).unwrap()
            };
            let (attempt, data, indices) = book.drag(request, now).unwrap();
            assert!(book.snapshot(now).busy);
            assert!(book.activate_drag(attempt));
            let seq = book.finish_drag(attempt, outcome, now).unwrap();
            assert!(!book.snapshot(now).busy);
            trace.push((attempt, data, indices, seq));
        }
        assert!(matches!(DragTarget::Photo(3).selection(&job), Err(Code::InvalidSelection)));
        (trace, book.close(now))
    };
    assert_eq!(run(false), run(true));
}

#[test]
fn only_ordered_whole_bundle_or_a_single_member() {
    let now = Instant::now();
    let mut b = Book::new();
    new_photo(&mut b, 1, now);
    let single = active(&b, now);
    assert!(b.drag(selection(&single, &[0], Kind::Bundle), now).is_err());
    append(&mut b, 2, now);
    append(&mut b, 3, now);
    let job = active(&b, now);
    for bad in [&[][..], &[0], &[0, 1], &[1, 0, 2], &[0, 0, 2]] {
        assert_eq!(b.drag(selection(&job, bad, Kind::Bundle), now).err(), Some(Code::InvalidSelection));
    }
    assert!(b.drag(selection(&job, &[0, 1], Kind::Single), now).is_err());
    let mut foreign = selection(&job, &[0], Kind::Single);
    foreign.photo_ids[0] = "other".into();
    assert_eq!(b.drag(foreign, now).err(), Some(Code::InvalidSelection));
    assert_eq!(b.drag(selection(&single, &[0], Kind::Single), now).err(), Some(Code::StaleJob));
    let (id, data, indices) = b.drag(selection(&job, &[1], Kind::Single), now).unwrap();
    assert_eq!((data, indices), (3, vec![1]));
    assert!(b.finish_drag(id, Outcome::Failed, now).is_some());
    let (_, _, indices) = b.drag(selection(&job, &[0, 1, 2], Kind::Bundle), now).unwrap();
    assert_eq!(indices, [0,1,2]);
}

#[test]
fn stale_completion_cannot_release_new_attempt() {
    let t = Instant::now();
    let mut b = Book::new();
    new_photo(&mut b, 11, t);
    let job = active(&b, t);
    let req = || selection(&job, &[0], Kind::Single);
    let (a, _, _) = b.drag(req(), t).unwrap();
    assert!(!b.activate_drag(a + 2));
    assert!(b.activate_drag(a));
    assert!(!b.activate_drag(a));
    assert_eq!(b.drag(req(), t).err(), Some(Code::Busy));
    assert_eq!(b.forget(&job.id, job.revision, t), Err(Code::Busy));
    b.finish_drag(a, Outcome::Cancelled, t).unwrap();
    let (c, _, _) = b.drag(req(), t).unwrap();
    assert!(b.activate_drag(c));
    assert_eq!(b.finish_drag(a, Outcome::Dropped, t), None);
    assert!(b.snapshot(t).busy);
    assert!(b.finish_drag(c, Outcome::Dropped, t).is_some());
    assert!(b.finish_drag(c, Outcome::Cancelled, t).is_none());
    b.forget(&job.id, job.revision, t).unwrap();
    let released = b.take_retired(t);
    assert_eq!(released, vec![(11, vec![lease::GRACE])]);
}

#[test]
fn expire_and_limit_are_independent_of_recent_selection() {
    let t = Instant::now();
    let mut b = Book::new();
    for i in 0..6 {
        new_photo(&mut b, i, t + Duration::from_secs(i as u64));
    }
    let now = t + Duration::from_secs(5);
    let jobs = b.snapshot(now).jobs;
    assert_eq!(jobs.len(), 5);
    assert_eq!(b.take_retired(now)[0].0, 0);
    b.show_recent(Some(&jobs[4].id), now).unwrap();
    assert_eq!(active(&b, now).id, jobs[4].id);
    assert_eq!(b.drag(selection(&jobs[0], &[0], Kind::Single), now).err(), Some(Code::StaleJob));
    b.show_recent(None, now).unwrap();
    assert_eq!(active(&b, now).id, jobs[0].id);
    assert!(b.snapshot(now + JOB_TTL).jobs.is_empty());
    b.expire(now + JOB_TTL);
    assert_eq!(b.take_retired(now + JOB_TTL).len(), 5);
}

#[test]
fn cancellation_append_and_reorder_are_transactional() {
    let mut b = Book::new();
    let t = Instant::now();
    new_photo(&mut b, 1, t);
    let first = active(&b, t);
    let req = Capture::Append { job_id: first.id.clone(), revision: first.revision };
    let ticket = b.begin_capture(req, t).unwrap();
    assert!(b.abort(ticket).is_some());
    assert!(b.prepare_capture(ticket, t).is_err());
    assert_eq!(active(&b, t), first);
    for i in 2..=5 { append(&mut b, i, t); }
    let full = active(&b, t);
    assert_eq!(full.photos.len(), 5);
    assert_eq!(b.begin_capture(Capture::Append {
        job_id: full.id.clone(), revision: full.revision,
    }, t), Err(Code::BundleFull));
    let (id, _, idx) = b.edit(&full.id, full.revision, &full.photos[1].id, t).unwrap();
    assert_eq!(idx, 1);
    b.commit_edit(id, Some(9), t + Duration::from_secs(1)).unwrap();
    let smaller = active(&b, t);
    assert_eq!(smaller.revision, full.revision + 1);
    assert_eq!(smaller.photos[1].id, full.photos[2].id);
    assert_eq!(smaller.expires_at, full.expires_at);
    assert_eq!(b.forget(&full.id, full.revision, t), Err(Code::StaleJob));
    let (id, _, idx) = b.copy(&smaller.id, smaller.revision, &smaller.photos[1].id, t).unwrap();
    assert_eq!(idx, 1);
    b.abort(id).unwrap();
    assert!(b.snapshot(t + JOB_TTL).jobs.is_empty());
}

#[test]
fn last_removal_and_expiry_during_append_do_not_resurrect_photos() {
    let t = Instant::now();
    let mut b = Book::new();
    new_photo(&mut b, 3, t);
    let job = active(&b, t);
    let (id, _, _) = b.edit(&job.id, job.revision, &job.photos[0].id, t).unwrap();
    b.commit_edit(id, None, t).unwrap();
    assert!(b.snapshot(t).jobs.is_empty());
    new_photo(&mut b, 4, t);
    let job = active(&b, t);
    let id = b.begin_capture(Capture::Append { job_id: job.id, revision: job.revision }, t).unwrap();
    b.prepare_capture(id, t).unwrap();
    assert_eq!(b.commit_capture(id, 5, (2,2), t + JOB_TTL), Err(Code::StaleJob));
    b.abort(id);
    assert!(b.snapshot(t + JOB_TTL).jobs.is_empty());
}

#[test]
fn reject_unexpected_path_and_unknown_capture_fields() {
    assert!(serde_json::from_str::<Selection>(
        r#"{"jobId":"one","revision":1,"kind":"single","photoIds":["a"],"path":"x"}"#
    ).is_err());
    assert!(serde_json::from_str::<Capture>(r#"{"mode":"new","path":"x"}"#).is_err());
    assert!(serde_json::from_str::<Capture>(r#"{"mode":"append","jobId":"q","revision":1}"#).is_ok());
}

#[test]
fn expiry_during_a_drag_hides_the_job_but_preserves_the_reader_until_completion() {
    let start = Instant::now();
    let mut book = Book::new();
    new_photo(&mut book, 8, start);
    let end = start + JOB_TTL;
    let job = active(&book, start);
    let (id, _, _) = book.drag(selection(&job, &[0], Kind::Single),
        end - Duration::from_millis(1)).unwrap();
    assert!(book.activate_drag(id));
    assert!(book.expire(end).is_none());
    assert!(book.snapshot(end).jobs.is_empty());
    assert!(book.take_retired(end).is_empty());
    assert!(book.thumbnail(&job.id, &job.photos[0].id, end).is_err());
    let dropped = end + Duration::from_secs(2);
    book.finish_drag(id, Outcome::Dropped, dropped).unwrap();
    assert!(book.expire(dropped).is_some());
    assert_eq!(book.take_retired(dropped), vec![(8, vec![lease::GRACE])]);
}

#[test]
fn replacing_a_bundle_does_not_transfer_or_erase_the_old_file_deadline() {
    let start = Instant::now();
    let mut book = Book::new();
    new_photo(&mut book, 1, start);
    append(&mut book, 2, start);
    append(&mut book, 3, start);
    let _ = book.take_retired(start);
    let prior = active(&book, start);
    let (id, _, _) = book.drag(selection(&prior, &[1], Kind::Single), start).unwrap();
    assert!(book.activate_drag(id));
    book.finish_drag(id, Outcome::Dropped, start).unwrap();
    let later = start + Duration::from_secs(100);
    let (edit, _, _) = book.edit(&prior.id, prior.revision, &prior.photos[1].id, later).unwrap();
    book.commit_edit(edit, Some(4), later).unwrap();
    let updated = active(&book, later);
    assert_eq!(updated.photos, vec![prior.photos[0].clone(), prior.photos[2].clone()]);
    assert_eq!(book.drag(selection(&prior, &[0, 1, 2], Kind::Bundle), later).err(),
        Some(Code::StaleJob));
    book.forget(&updated.id, updated.revision, later).unwrap();
    assert_eq!(book.take_retired(later), vec![
        (3, vec![Duration::ZERO, Duration::from_secs(800), Duration::ZERO]),
        (4, vec![Duration::ZERO, Duration::ZERO]),
    ]);
}

#[test]
fn previous_bundle_can_only_be_promoted_by_a_successful_capture() {
    let t = Instant::now();
    let mut book = Book::new();
    new_photo(&mut book, 10, t);
    let old = active(&book, t);
    let later = t + Duration::from_secs(100);
    new_photo(&mut book, 20, later);
    let newer = active(&book, later);
    book.show_recent(Some(&old.id), later).unwrap();
    assert_eq!(book.snapshot(later).jobs[0].id, newer.id);
    let extension = Capture::Append { job_id: old.id.clone(), revision: old.revision };
    let ticket = book.begin_capture(extension, later).unwrap();
    assert_eq!(book.prepare_capture(ticket, later), Ok(Some(10)));
    assert_eq!(book.commit_capture(ticket, 11, (0, 30), later), Err(Code::CaptureFailed));
    book.abort(ticket).unwrap();
    assert_eq!(book.snapshot(later).jobs, vec![newer.clone(), old.clone()]);
    append(&mut book, 11, later);
    let snapshot = book.snapshot(t + JOB_TTL);
    assert_eq!(snapshot.jobs.len(), 2);
    assert_eq!(snapshot.jobs[0].id, old.id);
    assert_eq!(snapshot.jobs[0].revision, old.revision + 1);
    assert_eq!(snapshot.jobs[1], newer);
    assert!(book.snapshot(later + JOB_TTL).jobs.is_empty());
}

#[test]
fn closing_with_a_pending_operation_is_conservative_and_idempotent() {
    let t = Instant::now();
    let mut book = Book::new();
    new_photo(&mut book, 7, t);
    append(&mut book, 8, t);
    let _ = book.take_retired(t);
    let job = active(&book, t);
    let (id, _, _) = book.drag(selection(&job, &[0, 1], Kind::Bundle), t).unwrap();
    assert!(book.activate_drag(id));
    assert_eq!(book.close(t), vec![(8, vec![lease::GRACE, lease::GRACE])]);
    assert_eq!(book.finish_drag(id, Outcome::Dropped, t), None);
    assert!(book.close(t).is_empty());
    assert!(book.snapshot(t).jobs.is_empty());
    assert!(!book.snapshot(t).busy);
}

fn merge(job: &Job) -> composition::Draft {
    composition::Draft {
        job_id:job.id.clone(), revision:job.revision, layout:composition::Layout::Vertical,
        photo_ids:job.photos.iter().map(|p|p.id.clone()).collect(), marks:vec![],
    }
}

#[test]
fn result_is_the_only_transferable_generation_and_source_needs_explicit_restore() {
    let mut book = Book::new();
    let now = Instant::now();
    new_photo(&mut book,1,now);
    append(&mut book,2,now);
    let original = active(&book,now);
    let (ticket,source,_) = book.compose(merge(&original),now).unwrap();
    assert_eq!(source,2);
    assert!(book.compose(merge(&original),now).is_err());
    assert!(book.idle_revision().is_err());
    assert!(book.begin_capture(Capture::New {},now).is_err());
    book.commit_composition(ticket,3,now).unwrap();
    assert!(book.commit_composition(ticket,4,now).is_err());
    let result = active(&book,now);
    assert_eq!(result.result,Some(composition::Output::Combined));
    assert_eq!(result.expires_at,original.expires_at);
    assert_eq!(result.photos.len(),1);
    assert_eq!((result.photos[0].width_px,result.photos[0].height_px),(32,72));
    assert_eq!(book.snapshot(now).jobs.len(),1);
    assert!(book.thumbnail(&original.id,&original.photos[0].id,now).is_err());
    assert!(book.drag(selection(&original,&[0,1],Kind::Bundle),now).is_err());
    assert!(book.copy(&result.id,result.revision,&original.photos[0].id,now).is_err());
    assert!(book.edit(&result.id,result.revision,&result.photos[0].id,now).is_err());
    assert!(book.begin_capture(Capture::Append {job_id:result.id.clone(),revision:result.revision},now).is_err());
    let (id,data,index) = book.copy(&result.id,result.revision,&result.photos[0].id,now).unwrap();
    assert_eq!((data,index),(3,0));
    book.abort(id);
    assert!(book.restore_source(&result.id,original.revision,now).is_err());
    book.restore_source(&result.id,result.revision,now).unwrap();
    let restored = active(&book,now);
    assert_eq!(restored.photos,original.photos);
    assert!(restored.result.is_none());
    assert_eq!(restored.revision,original.revision+2);
    assert!(book.drag(selection(&result,&[0],Kind::Single),now).is_err());
    assert!(book.drag(selection(&restored,&[0,1],Kind::Bundle),now).is_ok());
}

#[test]
fn transfer_leases_survive_restore_forget_install_and_close() {
    let now = Instant::now();
    for restore in [true,false] {
        let mut book = Book::new();
        new_photo(&mut book,1,now);
        append(&mut book,2,now);
        let _ = book.take_retired(now);
        let original = active(&book,now);
        let drag = |book:&mut Book<u32>,job:&Job,at| {
            let (id,_,_) = book.drag(selection(job,&[0],Kind::Single),at).unwrap();
            assert!(book.activate_drag(id));
            book.finish_drag(id,Outcome::Dropped,at).unwrap();
        };
        drag(&mut book,&original,now);
        let (id,_,_) = book.compose(merge(&original),now).unwrap();
        book.commit_composition(id,3,now).unwrap();
        let result = active(&book,now);
        drag(&mut book,&result,now+Duration::from_secs(1));
        let at = now+Duration::from_secs(2);
        if restore { book.restore_source(&result.id,result.revision,at).unwrap(); }
        let epoch = book.idle_revision().unwrap();
        book.reserve_install(epoch).unwrap();
        let holds = book.install_holds(at).unwrap();
        assert!(holds.contains(&(2,vec![Duration::from_secs(898),Duration::ZERO])));
        assert!(holds.contains(&(3,vec![Duration::from_secs(899)])));
        book.cancel_install();
        let current = active(&book,at);
        book.forget(&current.id,current.revision,at).unwrap();
        let ending = book.close(at);
        assert_eq!(ending.len(),2);
        for hold in holds { assert!(ending.contains(&hold)); }
    }
}

#[test]
fn aborted_or_expired_composition_never_overwrites_a_job_or_renews_its_lifetime() {
    let now = Instant::now();
    let mut book = Book::new();
    new_photo(&mut book,1,now);
    append(&mut book,2,now);
    let job = active(&book,now);
    let (first,_,_) = book.compose(merge(&job),now).unwrap();
    assert!(book.abort(first).is_some());
    assert_eq!(active(&book,now),job);
    let (next,_,_) = book.compose(merge(&job),now).unwrap();
    assert_eq!(book.commit_composition(first,3,now),Err(Code::StaleJob));
    assert_eq!(book.commit_composition(next,3,now+JOB_TTL),Err(Code::StaleJob));
    book.abort(next);
    assert!(book.snapshot(now+JOB_TTL).jobs.is_empty());
}
