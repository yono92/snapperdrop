use super::*;
use std::time::{Duration,Instant};

#[test]
fn automatic_count_is_one_one_two_including_first_failure_and_restart() {
    let now = Instant::now();
    let start = 1_700_000_000;
    let mut clock = Schedule::new(Preferences::default());
    assert!(clock.due(start, now).is_none());
    clock.toggle(true);
    let saved = clock.due(start, now).unwrap();
    clock.record(saved.clone(), now);
    // 전송 결과를 시계에 반영하지 않는다. 실패도 한 번이다.
    assert!(clock.due(start+86_340, now+Duration::from_secs(86_340)).is_none());
    let mut restart = Schedule::new(saved);
    restart.toggle(false);
    restart.toggle(true);
    assert!(restart.due(start+86_340, now).is_none());
    let resumed = restart.due(start+86_400, now).unwrap();
    restart.record(resumed, now);
    assert!(restart.due(start+86_401, now).is_none());
    let after_sleep = restart.due(start+4*86_400, now).unwrap();
    restart.record(after_sleep, now);
    assert!(restart.due(start+4*86_400, now).is_none());
}

#[test]
fn clock_rollback_offline_and_manual_checks_do_not_rearm_the_timer() {
    let mut clock = Schedule::new(Preferences { enabled:true, last_attempt_utc:Some(900_000) });
    let now = Instant::now();
    assert!(clock.due(1, now).is_none());
    clock.toggle(false);
    let mut engine = Engine::new("0.1.0", false);
    for seconds in [0, 86_400, 172_800] {
        assert!(clock.due(900_000+seconds, now).is_none());
    }
    let manual = engine.check().unwrap();
    assert_eq!(engine.check(), None);
    assert!(engine.checked(manual, Err(Fault::Network)));
    assert_eq!(clock.prefs.last_attempt_utc, Some(900_000));
    assert!(!clock.prefs.enabled);
}

#[test]
fn wait_for_an_active_transfer_without_consuming_the_due_time() {
    let clock = Schedule::new(Preferences { enabled:true, last_attempt_utc:None });
    let mut engine = Engine::new("0.1.0", true);
    let ticket = engine.check().unwrap();
    engine.checked(ticket, Ok(Some(super::tests::release())));
    let id = engine.snapshot().attempt_id.unwrap();
    engine.download(&id).unwrap();
    assert!(!engine.can_check());
    engine.cancel(&id).unwrap();
    assert!(engine.can_check());
    assert!(clock.due(12, Instant::now()).is_some());
}
