use std::time::Duration;

use backon::{BackoffBuilder, ExponentialBackoff, ExponentialBuilder};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::core::Tell;
use crate::{Change, ConnectivityStatus};

enum Standing {
    /// Not reached; tried again at `again`.
    Away {
        again: Instant,
    },
    Asked,
    Answered,
    Reaching {
        task: AbortHandle,
    },
    /// `in_step`: whether the stream brought the client in step with the server.
    Open {
        task: AbortHandle,
        in_step: bool,
    },
}

impl Standing {
    fn connectivity(&self) -> ConnectivityStatus {
        match self {
            Self::Away { .. } => ConnectivityStatus::Offline,
            Self::Asked | Self::Reaching { .. } => ConnectivityStatus::Connecting,
            Self::Answered | Self::Open { .. } => ConnectivityStatus::Online,
        }
    }

    fn task(&self) -> Option<&AbortHandle> {
        match self {
            Self::Reaching { task } | Self::Open { task, .. } => Some(task),
            _ => None,
        }
    }
}

/// The UI is told of a change in what it was told, not of every change in what goes on.
pub(crate) struct Link {
    standing: Standing,
    /// What the UI heard last.
    told: ConnectivityStatus,
    backoff: Backoff,
}

impl Default for Link {
    fn default() -> Self {
        Self {
            // Not reached yet: tried as soon as anything asks for the server.
            standing: Standing::Away {
                again: Instant::now(),
            },
            told: ConnectivityStatus::Offline,
            backoff: Backoff::default(),
        }
    }
}

impl Link {
    /// Says how long the wait is.
    pub(crate) fn away(&mut self, emit: Tell<'_>) -> Duration {
        let wait = self.backoff.next();
        self.became(
            Standing::Away {
                again: Instant::now() + wait,
            },
            emit,
        );
        wait
    }

    pub(crate) fn asking(&mut self, emit: Tell<'_>) {
        self.became(Standing::Asked, emit);
    }

    pub(crate) fn answered(&mut self, emit: Tell<'_>) {
        self.backoff.reset();
        self.became(Standing::Answered, emit);
    }

    pub(crate) fn reaching(&mut self, task: AbortHandle, emit: Tell<'_>) {
        self.became(Standing::Reaching { task }, emit);
    }

    pub(crate) fn taken(&mut self, emit: Tell<'_>) {
        self.backoff.reset();
        // The task goes on reading: it is not stopped, only handed over.
        if let Standing::Reaching { task } = &self.standing {
            self.standing = Standing::Open {
                task: task.clone(),
                in_step: false,
            };
        }
        self.said(ConnectivityStatus::Online, emit);
    }

    pub(crate) fn brought_in_step(&mut self) {
        if let Standing::Open { in_step, .. } = &mut self.standing {
            *in_step = true;
        }
    }

    /// Ends the stream without a word; whoever calls says what comes next.
    pub(crate) fn stops(&mut self) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.standing = Standing::Away {
            again: Instant::now(),
        };
    }

    /// When the server is tried again, if it is.
    pub(crate) fn again(&self) -> Option<Instant> {
        match self.standing {
            Standing::Away { again } => Some(again),
            _ => None,
        }
    }

    pub(crate) fn due(&self, now: Instant) -> bool {
        matches!(self.standing, Standing::Away { again } if again <= now)
    }

    /// Whether the stream may bring something.
    pub(crate) fn open(&self) -> bool {
        matches!(
            self.standing,
            Standing::Reaching { .. } | Standing::Open { .. }
        )
    }

    /// What is asked of the server can be asked now.
    pub(crate) fn in_step(&self) -> bool {
        matches!(self.standing, Standing::Open { in_step: true, .. })
    }

    fn became(&mut self, next: Standing, emit: Tell<'_>) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.said(next.connectivity(), emit);
        self.standing = next;
    }

    fn said(&mut self, told: ConnectivityStatus, emit: Tell<'_>) {
        if self.told != told {
            self.told = told;
            emit(Change::Connectivity(told));
        }
    }
}

const LONGEST: Duration = Duration::from_secs(30);

/// Half a second, twice as long each time, up to [`LONGEST`].
pub(crate) struct Backoff(ExponentialBackoff);

fn made() -> ExponentialBackoff {
    ExponentialBuilder::new()
        .with_min_delay(Duration::from_millis(500))
        .with_max_delay(LONGEST)
        .with_factor(2.0)
        .without_max_times()
        .build()
}

impl Backoff {
    pub fn next(&mut self) -> Duration {
        // The waits are made without end, so there is always one.
        self.0.next().unwrap_or(LONGEST)
    }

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
