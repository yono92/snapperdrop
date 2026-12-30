use super::*;
use crate::domain::{
    launch::{Action, Launch},
    Capture, Code,
};

#[test]
fn startup_replays_at_most_one_request_and_restart_suppresses_capture() {
    let mut normal = Launch::new(Some(Action::Recent));
    let mut restart = Launch::new(Some(Action::Capture));
    restart.suppress_startup();
    for action in [Action::Capture, Action::Capture, Action::Recent] {
        assert_eq!(normal.request(action), None);
        assert_eq!(restart.request(action), None);
    }
    assert_eq!(normal.ready(), Some(Action::Capture));
    assert_eq!(normal.ready(), None);
    assert_eq!(restart.ready(), None);
    assert_eq!(restart.request(Action::Recent), Some(Action::Recent));
}

#[test]
fn cancelled_region_and_late_completion_do_not_touch_the_next_request() {
    let mut book = Library::new();
    let now = Instant::now();
    let first = book.begin_capture(Capture::New {}, now).unwrap();
    assert_eq!(book.begin_capture(Capture::New {}, now), Err(Code::Busy));
    assert!(book.abort(first).is_some());
    let next = book.begin_capture(Capture::New {}, now).unwrap();
    assert!(book.prepare_capture(first, now).is_err());
    assert!(book.abort(first).is_none());
    assert!(book.selecting(next));
    assert!(book.prepare_capture(next, now).unwrap().is_none());
    assert!(book.prepare_capture(next, now).is_err());
    assert!(book.abort(next).is_some());
    assert!(book.snapshot(now).jobs.is_empty());
}
