use super::*;
use crate::domain::{Capture, Code};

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
