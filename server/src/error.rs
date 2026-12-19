use spider_proto::spider::v1::Reason;
use tonic::Status;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("sign in first")]
    Unauthenticated,
    /// The client is not told which, so that nobody can probe for addresses.
    #[error("wrong email or password")]
    InvalidCredentials,
    #[error("wrong refresh token")]
    InvalidRefreshToken,
    #[error("{email} is not a member of {workspace}")]
    NotMember { email: String, workspace: String },
    #[error("unknown workspace {0}")]
    UnknownWorkspace(String),
    #[error("invalid email {0}")]
    InvalidEmail(String),
    #[error("too many attempts, try later")]
    TooManyAttempts,
    #[error("{0} not found")]
    NotFound(&'static str),
    #[error("not allowed")]
    Forbidden,
    #[error("{0}")]
    InvalidArgument(&'static str),
}

impl Error {
    fn reason(&self) -> Reason {
        match self {
            Self::Unauthenticated => Reason::Unauthenticated,
            Self::InvalidCredentials => Reason::InvalidCredentials,
            Self::InvalidRefreshToken => Reason::InvalidRefreshToken,
            Self::NotMember { .. } => Reason::NotMember,
            Self::UnknownWorkspace(_) => Reason::UnknownWorkspace,
            Self::InvalidEmail(_) => Reason::InvalidEmail,
            Self::TooManyAttempts => Reason::TooManyAttempts,
            Self::NotFound(_) => Reason::NotFound,
            Self::Forbidden => Reason::Forbidden,
            Self::InvalidArgument(_) => Reason::InvalidArgument,
        }
    }
}

impl From<Error> for Status {
    fn from(error: Error) -> Status {
        spider_proto::failure::turned_down(error.reason(), error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use spider_proto::failure::reason_of;
    use spider_proto::spider::v1::Reason;
    use tonic::Code;

    use super::{Error, Status};

    #[test]
    fn every_refusal_carries_its_reason_under_its_code() {
        let refusals: [(Error, Reason, Code); 10] = [
            (
                Error::Unauthenticated,
                Reason::Unauthenticated,
                Code::Unauthenticated,
            ),
            (
                Error::InvalidCredentials,
                Reason::InvalidCredentials,
                Code::Unauthenticated,
            ),
            (
                Error::InvalidRefreshToken,
                Reason::InvalidRefreshToken,
                Code::Unauthenticated,
            ),
            (
                Error::NotMember {
                    email: "pavel@artek.example".into(),
                    workspace: "artek-2026".into(),
                },
                Reason::NotMember,
                Code::PermissionDenied,
            ),
            (
                Error::UnknownWorkspace("artek-2027".into()),
                Reason::UnknownWorkspace,
                Code::NotFound,
            ),
            (
                Error::InvalidEmail("pavel".into()),
                Reason::InvalidEmail,
                Code::InvalidArgument,
            ),
            (
                Error::TooManyAttempts,
                Reason::TooManyAttempts,
                Code::ResourceExhausted,
            ),
            (
                Error::NotFound("conversation"),
                Reason::NotFound,
                Code::NotFound,
            ),
            (Error::Forbidden, Reason::Forbidden, Code::PermissionDenied),
            (
                Error::InvalidArgument("the text is empty"),
                Reason::InvalidArgument,
                Code::InvalidArgument,
            ),
        ];
        for (error, reason, code) in refusals {
            let status = Status::from(error);
            assert_eq!(status.code(), code, "{reason:?}");
            assert_eq!(reason_of(&status), Some(reason));
            assert!(!status.message().is_empty(), "{reason:?} says why in words");
        }
    }
}
