use super::Outcome;
use std::time::{Duration, Instant};

pub const GRACE: Duration = Duration::from_secs(15 * 60);

#[derive(Default, Clone)]
pub struct FileLease {
    active_readers: usize,
    keep_until: Option<Instant>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_does_not_shorten_a_drop_and_active_readers_block_cleanup() {
        let t = Instant::now();
        let mut l = FileLease::default();
        l.acquire();
        l.release(Outcome::Dropped, t);
        l.acquire();
        l.release(Outcome::Cancelled, t + Duration::from_secs(30));
        for seconds in [0,30,590,610,899] {
            assert!(!l.free(t + Duration::from_secs(seconds)));
        }
        assert!(l.free(t + GRACE));
        l.acquire();
        assert!(!l.free(t + GRACE));
        l.release(Outcome::Dropped,t + GRACE);
        assert!(!l.free(t + GRACE + Duration::from_secs(899)));
        assert!(l.free(t + GRACE + GRACE));
    }
}

impl FileLease {
    pub fn acquire(&mut self) { self.active_readers += 1; }

    pub fn release(&mut self, outcome: Outcome, now: Instant) {
        self.active_readers = self.active_readers.saturating_sub(1);
        if outcome == Outcome::Dropped {
            self.keep_until = Some(self.keep_until.map_or(now + GRACE, |t| t.max(now + GRACE)));
        }
    }

    #[cfg(test)]
    pub fn free(&self, now: Instant) -> bool {
        self.active_readers == 0 && self.keep_until.is_none_or(|t| t <= now)
    }

    pub fn remaining(&self, now: Instant) -> Duration {
        if self.active_readers > 0 { return GRACE; }
        self.keep_until.map_or(Duration::ZERO, |t| t.saturating_duration_since(now))
    }
}
