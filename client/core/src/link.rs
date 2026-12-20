use std::time::Duration;

use backon::{BackoffBuilder, ExponentialBackoff, ExponentialBuilder};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::{Change, ConnectivityStatus};

enum Standing {
    /// Not reached; tried again at `retry_at`.
    Offline {
        retry_at: Instant,
    },
    Checking,
    SignedIn,
    OpeningStream {
        task: AbortHandle,
    },
    /// `in_step`: whether the stream brought the client in step with the server.
    Streaming {
        task: AbortHandle,
        in_step: bool,
    },
}

impl Standing {
    fn connectivity(&self) -> ConnectivityStatus {
        match self {
            Self::Offline { .. } => ConnectivityStatus::Offline,
            Self::Checking | Self::OpeningStream { .. } => ConnectivityStatus::Connecting,
            Self::SignedIn | Self::Streaming { .. } => ConnectivityStatus::Online,
        }
    }

    fn task(&self) -> Option<&AbortHandle> {
        match self {
            Self::OpeningStream { task } | Self::Streaming { task, .. } => Some(task),
            _ => None,
        }
    }
}

/// How the core stands with the server's stream. Every change of it gives back what the UI has
/// not heard of the link yet: a change only in what the UI was told, not in all that goes on.
pub(crate) struct ServerLink {
    standing: Standing,
    /// What the UI heard last.
    last_told: ConnectivityStatus,
    backoff: Backoff,
}

impl Default for ServerLink {
    fn default() -> Self {
        Self {
            // Not reached yet: tried as soon as anything asks for the server.
            standing: Standing::Offline {
                retry_at: Instant::now(),
            },
            last_told: ConnectivityStatus::Offline,
            backoff: Backoff::default(),
        }
    }
}

/// The link owns the task behind the stream: gone itself, it stops the stream.
impl Drop for ServerLink {
    fn drop(&mut self) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
    }
}

impl ServerLink {
    /// Says how long the wait is, and what the UI has not heard of the link yet.
    pub(crate) fn went_offline(&mut self) -> (Duration, Option<Change>) {
        let wait = self.backoff.next();
        let told = self.transition_to(Standing::Offline {
            retry_at: Instant::now() + wait,
        });
        (wait, told)
    }

    pub(crate) fn checking(&mut self) -> Option<Change> {
        self.transition_to(Standing::Checking)
    }

    pub(crate) fn signed_in(&mut self) -> Option<Change> {
        self.backoff.reset();
        self.transition_to(Standing::SignedIn)
    }

    pub(crate) fn opening_stream(&mut self, task: AbortHandle) -> Option<Change> {
        self.transition_to(Standing::OpeningStream { task })
    }

    pub(crate) fn stream_opened(&mut self) -> Option<Change> {
        self.backoff.reset();
        // The task goes on reading: it is not stopped, only handed over.
        if let Standing::OpeningStream { task } = &self.standing {
            self.standing = Standing::Streaming {
                task: task.clone(),
                in_step: false,
            };
        }
        self.tell_connectivity(ConnectivityStatus::Online)
    }

    pub(crate) fn brought_in_step(&mut self) {
        if let Standing::Streaming { in_step, .. } = &mut self.standing {
            *in_step = true;
        }
    }

    /// Ends the stream without a word; whoever calls says what comes next.
    pub(crate) fn stream_stopped(&mut self) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.standing = Standing::Offline {
            retry_at: Instant::now(),
        };
    }

    /// Ends the stream while the session stands: the member is in still, and nothing of the server is due.
    pub(crate) fn close_stream(&mut self) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.standing = Standing::SignedIn;
    }

    /// When the server is tried again, if it is.
    pub(crate) fn retry_at(&self) -> Option<Instant> {
        match self.standing {
            Standing::Offline { retry_at } => Some(retry_at),
            _ => None,
        }
    }

    pub(crate) fn due(&self, now: Instant) -> bool {
        matches!(self.standing, Standing::Offline { retry_at } if retry_at <= now)
    }

    /// Whether the stream may bring something.
    pub(crate) fn open(&self) -> bool {
        matches!(
            self.standing,
            Standing::OpeningStream { .. } | Standing::Streaming { .. }
        )
    }

    /// What is asked of the server can be asked now.
    pub(crate) fn in_step(&self) -> bool {
        matches!(self.standing, Standing::Streaming { in_step: true, .. })
    }

    fn transition_to(&mut self, next: Standing) -> Option<Change> {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        let told = self.tell_connectivity(next.connectivity());
        self.standing = next;
        told
    }

    /// The change of what the UI heard of the link, when it would hear differently now.
    fn tell_connectivity(&mut self, status: ConnectivityStatus) -> Option<Change> {
        if self.last_told != status {
            self.last_told = status;
            Some(Change::Connectivity(status))
        } else {
            None
        }
    }
}

const LONGEST: Duration = Duration::from_secs(30);

/// Half a second, twice as long each time, up to [`LONGEST`].
pub(crate) struct Backoff(ExponentialBackoff);

fn new_backoff() -> ExponentialBackoff {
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
        self.0 = new_backoff();
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self(new_backoff())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Backoff, ServerLink};

    #[tokio::test]
    async fn a_link_that_is_gone_stops_the_task_of_its_stream() {
        let task = tokio::spawn(std::future::pending::<()>());
        let mut link = ServerLink::default();
        link.opening_stream(task.abort_handle());
        drop(link);
        let ended = tokio::time::timeout(Duration::from_secs(2), task).await;
        let cancelled = matches!(ended, Ok(Err(error)) if error.is_cancelled());
        assert!(cancelled, "the task of the stream is stopped with the link");
    }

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
