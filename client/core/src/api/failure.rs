//! Why a call did not go through, what the server says about it, and
//! whether it is worth trying again.

use std::error::Error as _;

use tonic::Status;

/// Why the server turned a call down. It is what the client may tell
/// apart, and part of the contract with the server: it comes typed off the
/// status, the way `spider_proto::failure` puts it there.
pub use spider_proto::spider::v1::Reason;

/// What spoiled a call.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// The server was not reached, or did not answer in time.
    #[error("the server was not reached")]
    Unreachable(#[source] tonic::transport::Error),
    #[error(transparent)]
    Status(#[from] Status),
    /// The server answered, but not with what the answer is made of.
    #[error("the answer is not whole: {0}")]
    Incomplete(&'static str),
    /// The server would not keep the session alive.
    #[error("the session is over")]
    SessionOver,
}

impl From<tonic::transport::Error> for Failure {
    fn from(error: tonic::transport::Error) -> Self {
        Self::Unreachable(error)
    }
}

impl Failure {
    /// Whether nothing answered: the server was not reached, or did not
    /// answer in time. The client makes such a status itself, and what it
    /// makes has a source; what the server sends has none.
    pub fn not_reached(&self) -> bool {
        match self {
            Failure::Unreachable(_) => true,
            Failure::Status(status) => status.source().is_some(),
            Failure::Incomplete(_) | Failure::SessionOver => false,
        }
    }

    /// Why the server turned the call down; `None` when the server was not
    /// reached, or does not say.
    pub fn reason(&self) -> Option<Reason> {
        let Failure::Status(status) = self else {
            return None;
        };
        spider_proto::failure::reason_of(status)
    }

    /// Whether the same call may be tried again later. What the server
    /// turned down for good is not.
    pub fn transient(&self) -> bool {
        match self {
            Failure::Unreachable(_) => true,
            // Whatever became of it on the way, the server said nothing
            // against it.
            Failure::Status(status) if status.source().is_some() => true,
            Failure::Status(status) => match status.code() {
                tonic::Code::Unavailable | tonic::Code::DeadlineExceeded => true,
                // The address has to wait; a server that is out of breath
                // may not be in a moment.
                tonic::Code::ResourceExhausted => self.reason() != Some(Reason::TooManyAttempts),
                _ => false,
            },
            Failure::Incomplete(_) | Failure::SessionOver => false,
        }
    }

    /// Whether nothing can be called any more under this session.
    pub fn session_over(&self) -> bool {
        matches!(self, Failure::SessionOver)
    }
}

#[cfg(test)]
mod tests {
    use tonic::{Code, Status};

    use super::{Failure, Reason};

    /// A failure of the status the server gives with `reason`.
    fn turned_down(code: Code, reason: Reason) -> Failure {
        let status = spider_proto::failure::turned_down(reason, "turned down");
        assert_eq!(status.code(), code, "the reason and the code agree");
        status.into()
    }

    #[test]
    fn the_reason_of_a_status_is_read_typed() {
        assert_eq!(
            turned_down(Code::NotFound, Reason::NotFound).reason(),
            Some(Reason::NotFound)
        );
        assert_eq!(
            turned_down(Code::PermissionDenied, Reason::NotMember).reason(),
            Some(Reason::NotMember)
        );
        // Said by another server, not reached, or not whole: no reason.
        assert_eq!(Failure::from(Status::unknown("x")).reason(), None);
        assert_eq!(Failure::Incomplete("user").reason(), None);
    }

    #[test]
    fn only_what_the_client_made_itself_says_the_server_was_not_reached() {
        // Made on the way: nothing answered, and the call may be made again.
        let refused = std::io::Error::new(std::io::ErrorKind::ConnectionRefused, "no connection");
        let made = Failure::from(Status::from_error(Box::new(refused)));
        assert!(made.not_reached());
        assert!(made.transient());
        // Sent by the server: it answered.
        let sent = turned_down(Code::ResourceExhausted, Reason::TooManyAttempts);
        assert!(!sent.not_reached());
        assert!(!Failure::Incomplete("user").not_reached());
    }

    #[test]
    fn what_the_server_did_not_answer_may_be_tried_again() {
        assert!(Failure::from(Status::unavailable("unavailable")).transient());
        assert!(Failure::from(Status::deadline_exceeded("slow")).transient());
        assert!(Failure::from(Status::resource_exhausted("busy")).transient());
    }

    #[test]
    fn what_the_server_turned_down_for_good_may_not() {
        assert!(!turned_down(Code::NotFound, Reason::NotFound).transient());
        assert!(!turned_down(Code::InvalidArgument, Reason::InvalidArgument).transient());
        // However long it waits, the address is not tried again before its
        // time.
        assert!(!turned_down(Code::ResourceExhausted, Reason::TooManyAttempts).transient());
        assert!(!Failure::SessionOver.transient());
    }

    #[test]
    fn only_a_dead_session_is_over() {
        assert!(Failure::SessionOver.session_over());
        assert!(!turned_down(Code::Unauthenticated, Reason::Unauthenticated).session_over());
    }
}
