//! How the core stands with the server: whether the stream is open and
//! brought the client in step, when the server is tried again, and what the
//! UI was told of it. Nowhere else is any of this kept.

use std::time::Duration;

use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::port::{Change, Connection};

use super::{Tell, backoff::Backoff};

/// Where the core stands with the server.
enum Standing {
    /// The server is not reached. It is tried again then.
    Away { again: Instant },
    /// The server is asked for the spaces to choose from.
    Asked,
    /// The server answered them. Nobody is signed in, so nothing is streamed.
    Answered,
    /// The stream is asked for, and the server has not taken the call yet.
    Reaching { task: AbortHandle },
    /// The stream is open, read by its task. Whether it brought the client
    /// in step with the server.
    Open { task: AbortHandle, in_step: bool },
}

impl Standing {
    /// How the UI says of it.
    fn connection(&self) -> Connection {
        match self {
            Self::Away { .. } => Connection::Offline,
            Self::Asked | Self::Reaching { .. } => Connection::Connecting,
            Self::Answered | Self::Open { .. } => Connection::Online,
        }
    }

    fn task(&self) -> Option<&AbortHandle> {
        match self {
            Self::Reaching { task } | Self::Open { task, .. } => Some(task),
            _ => None,
        }
    }
}

/// How the core stands with the server. The UI is told of a change in what
/// it was told, not of every change in what goes on.
pub(super) struct Link {
    standing: Standing,
    /// What the UI heard last.
    told: Connection,
    /// The waits from one try of the server to the next.
    backoff: Backoff,
}

impl Default for Link {
    fn default() -> Self {
        Self {
            // Not reached yet: tried as soon as anything asks for the server.
            standing: Standing::Away {
                again: Instant::now(),
            },
            told: Connection::Offline,
            backoff: Backoff::default(),
        }
    }
}

impl Link {
    /// The server is not reached: said so, and tried again later, a little
    /// later each time. Says how long the wait is.
    pub(super) fn away(&mut self, emit: Tell<'_>) -> Duration {
        let wait = self.backoff.next();
        self.became(
            Standing::Away {
                again: Instant::now() + wait,
            },
            emit,
        );
        wait
    }

    /// The server is asked for the spaces to choose from.
    pub(super) fn asking(&mut self, emit: Tell<'_>) {
        self.became(Standing::Asked, emit);
    }

    /// The server answered: the sign-in screen can go on.
    pub(super) fn answered(&mut self, emit: Tell<'_>) {
        self.backoff.reset();
        self.became(Standing::Answered, emit);
    }

    /// The stream is asked for, and will be read by `task`.
    pub(super) fn reaching(&mut self, task: AbortHandle, emit: Tell<'_>) {
        self.became(Standing::Reaching { task }, emit);
    }

    /// The server took the call: the stream is open.
    pub(super) fn taken(&mut self, emit: Tell<'_>) {
        self.backoff.reset();
        // The task goes on reading: it is not stopped, only handed over.
        if let Standing::Reaching { task } = &self.standing {
            self.standing = Standing::Open {
                task: task.clone(),
                in_step: false,
            };
        }
        self.said(Connection::Online, emit);
    }

    /// The stream brought the client in step with the server.
    pub(super) fn brought_in_step(&mut self) {
        if let Standing::Open { in_step, .. } = &mut self.standing {
            *in_step = true;
        }
    }

    /// Ends the stream without a word. Whoever ended the session says what
    /// comes next: that the server is looked for, or that it is not there.
    pub(super) fn stops(&mut self) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.standing = Standing::Away {
            again: Instant::now(),
        };
    }

    /// When the server is tried again, if it is.
    pub(super) fn again(&self) -> Option<Instant> {
        match self.standing {
            Standing::Away { again } => Some(again),
            _ => None,
        }
    }

    /// Whether it is time to try the server again.
    pub(super) fn due(&self, now: Instant) -> bool {
        matches!(self.standing, Standing::Away { again } if again <= now)
    }

    /// Whether the stream may bring something.
    pub(super) fn open(&self) -> bool {
        matches!(
            self.standing,
            Standing::Reaching { .. } | Standing::Open { .. }
        )
    }

    /// Whether the stream brought the client in step with the server: what
    /// is asked of the server can be asked now.
    pub(super) fn in_step(&self) -> bool {
        matches!(self.standing, Standing::Open { in_step: true, .. })
    }

    /// Stands as `next` from now on. A stream that is no longer waited for
    /// is not read any more.
    fn became(&mut self, next: Standing, emit: Tell<'_>) {
        if let Some(task) = self.standing.task() {
            task.abort();
        }
        self.said(next.connection(), emit);
        self.standing = next;
    }

    /// Tells the UI, unless it heard the same before.
    fn said(&mut self, told: Connection, emit: Tell<'_>) {
        if self.told != told {
            self.told = told;
            emit(Change::Connection(told));
        }
    }
}
