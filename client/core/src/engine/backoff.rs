//! How long to wait before trying the server again: twice as long each
//! time, up to a limit.

use std::time::Duration;

/// After what went wrong once.
const FIRST: Duration = Duration::from_millis(500);
/// After what kept going wrong.
const LONGEST: Duration = Duration::from_secs(30);

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Backoff {
    wait: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self { wait: FIRST }
    }
}

impl Backoff {
    /// How long to wait this time; the next time is longer.
    pub fn next(&mut self) -> Duration {
        let wait = self.wait;
        self.wait = self.wait.saturating_mul(2).min(LONGEST);
        wait
    }

    /// What went wrong stopped going wrong: the next wait is short again.
    pub fn reset(&mut self) {
        self.wait = FIRST;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Backoff;

    #[test]
    fn each_wait_is_twice_the_one_before_up_to_a_limit() {
        let mut backoff = Backoff::default();
        let waits: Vec<Duration> = (0..8).map(|_| backoff.next()).collect();
        assert_eq!(
            waits,
            [
                Duration::from_millis(500),
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(4),
                Duration::from_secs(8),
                Duration::from_secs(16),
                Duration::from_secs(30),
                Duration::from_secs(30),
            ]
        );
    }

    #[test]
    fn once_it_went_well_the_next_wait_is_short_again() {
        let mut backoff = Backoff::default();
        for _ in 0..5 {
            backoff.next();
        }
        backoff.reset();
        assert_eq!(backoff.next(), Duration::from_millis(500));
    }
}
