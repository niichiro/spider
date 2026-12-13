//! How long to wait before trying the server again: twice as long each
//! time, up to a limit.

use std::time::Duration;

use backon::{BackoffBuilder, ExponentialBackoff, ExponentialBuilder};

/// After what kept going wrong: the longest wait.
const LONGEST: Duration = Duration::from_secs(30);

/// The waits from one try to the next: half a second, twice as long each
/// time, up to [`LONGEST`]. `backon` makes them.
pub(super) struct Backoff(ExponentialBackoff);

/// Half a second, and for as long as the server is away.
fn made() -> ExponentialBackoff {
    ExponentialBuilder::new()
        .with_min_delay(Duration::from_millis(500))
        .with_max_delay(LONGEST)
        .with_factor(2.0)
        .without_max_times()
        .build()
}

impl Backoff {
    /// How long to wait this time; the next time is longer.
    pub fn next(&mut self) -> Duration {
        // The waits are made without end, so there is always one.
        self.0.next().unwrap_or(LONGEST)
    }

    /// What went wrong stopped going wrong: the next wait is short again.
    pub fn reset(&mut self) {
        self.0 = made();
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self(made())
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

    #[test]
    fn the_waits_go_on_as_long_as_the_server_is_away() {
        let mut backoff = Backoff::default();
        for _ in 0..6 {
            backoff.next();
        }
        // The crate's own waits end after a few; these are made to go on.
        for _ in 0..100 {
            assert_eq!(backoff.next(), Duration::from_secs(30));
        }
    }
}
