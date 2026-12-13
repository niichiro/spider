//! What can go wrong in a call, and how it reaches the client: a gRPC status
//! whose `reason` is stable enough for the client to branch on.

use std::collections::HashMap;

use tonic::{Code, Status};
use tonic_types::{ErrorDetails, StatusExt};

/// Why a call did not go through.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("sign in first")]
    Unauthenticated,
    /// The address may be unknown or the password wrong: the client is not
    /// told which, so that nobody can probe for addresses.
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
    /// What the client branches on; part of the contract.
    fn reason(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidCredentials => "invalid_credentials",
            Self::InvalidRefreshToken => "invalid_refresh_token",
            Self::NotMember { .. } => "not_member",
            Self::UnknownWorkspace(_) => "unknown_workspace",
            Self::InvalidEmail(_) => "invalid_email",
            Self::TooManyAttempts => "too_many_attempts",
            Self::NotFound(_) => "not_found",
            Self::Forbidden => "forbidden",
            Self::InvalidArgument(_) => "invalid_argument",
        }
    }

    fn code(&self) -> Code {
        match self {
            Self::Unauthenticated | Self::InvalidCredentials | Self::InvalidRefreshToken => {
                Code::Unauthenticated
            }
            Self::NotMember { .. } | Self::Forbidden => Code::PermissionDenied,
            Self::UnknownWorkspace(_) | Self::NotFound(_) => Code::NotFound,
            Self::InvalidEmail(_) | Self::InvalidArgument(_) => Code::InvalidArgument,
            Self::TooManyAttempts => Code::ResourceExhausted,
        }
    }
}

impl From<Error> for Status {
    fn from(error: Error) -> Status {
        let details = ErrorDetails::with_error_info(error.reason(), "spider", HashMap::new());
        Status::with_error_details(error.code(), error.to_string(), details)
    }
}
