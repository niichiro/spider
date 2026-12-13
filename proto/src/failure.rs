//! A call that did not go through, as it travels: the code on the status,
//! the reason typed in its details. Both ends go through here — the server
//! to say, the client to hear — so that nobody reads a reason off a text.

use prost::Message;
use prost_types::Any;
use tonic::{Code, Status};

use crate::spider::v1::{ErrorDetail, Reason};

/// Where the detail of this contract is found among the details of a status.
const DETAIL: &str = "type.googleapis.com/spider.v1.ErrorDetail";

impl Reason {
    /// The code every status with this reason has.
    pub fn code(self) -> Code {
        match self {
            Self::Unauthenticated | Self::InvalidCredentials | Self::InvalidRefreshToken => {
                Code::Unauthenticated
            }
            Self::NotMember | Self::Forbidden => Code::PermissionDenied,
            Self::UnknownWorkspace | Self::NotFound => Code::NotFound,
            Self::InvalidEmail | Self::InvalidArgument => Code::InvalidArgument,
            Self::TooManyAttempts => Code::ResourceExhausted,
            Self::Unspecified => Code::Unknown,
        }
    }
}

/// `google.rpc.Status`: what the richer error model of gRPC puts into the
/// details of a status — its code, its text, and details of its own.
#[derive(Clone, PartialEq, prost::Message)]
struct RpcStatus {
    #[prost(int32, tag = "1")]
    code: i32,
    #[prost(string, tag = "2")]
    message: String,
    #[prost(message, repeated, tag = "3")]
    details: Vec<Any>,
}

/// The status that turns a call down for `reason`, saying `message`.
pub fn turned_down(reason: Reason, message: impl Into<String>) -> Status {
    let code = reason.code();
    let message = message.into();
    let detail = Any {
        type_url: DETAIL.to_owned(),
        value: ErrorDetail {
            reason: reason as i32,
        }
        .encode_to_vec(),
    };
    let said = RpcStatus {
        code: code as i32,
        message: message.clone(),
        details: vec![detail],
    };
    Status::with_details(code, message, said.encode_to_vec().into())
}

/// Why the status turned the call down, when it says so as this contract
/// does; `None` when nothing answered, when another server answered, or
/// when the reason is not one this client was built for.
pub fn reason_of(status: &Status) -> Option<Reason> {
    let said = RpcStatus::decode(status.details()).ok()?;
    let detail = said
        .details
        .iter()
        .find(|detail| detail.type_url == DETAIL)
        .and_then(|detail| ErrorDetail::decode(detail.value.as_slice()).ok())?;
    Reason::try_from(detail.reason)
        .ok()
        .filter(|reason| *reason != Reason::Unspecified)
}

#[cfg(test)]
mod tests {
    use prost::Message;
    use prost_types::Any;
    use tonic::{Code, Status};

    use super::{DETAIL, ErrorDetail, Reason, RpcStatus, reason_of, turned_down};

    /// A status of the standard make, carrying `details`.
    fn carrying(code: Code, details: Vec<Any>) -> Status {
        let said = RpcStatus {
            code: code as i32,
            message: "x".to_owned(),
            details,
        };
        Status::with_details(code, "x", said.encode_to_vec().into())
    }

    #[test]
    fn every_reason_comes_back_typed_with_its_code() {
        let reasons = [
            (Reason::Unauthenticated, Code::Unauthenticated),
            (Reason::InvalidCredentials, Code::Unauthenticated),
            (Reason::InvalidRefreshToken, Code::Unauthenticated),
            (Reason::NotMember, Code::PermissionDenied),
            (Reason::UnknownWorkspace, Code::NotFound),
            (Reason::InvalidEmail, Code::InvalidArgument),
            (Reason::TooManyAttempts, Code::ResourceExhausted),
            (Reason::NotFound, Code::NotFound),
            (Reason::Forbidden, Code::PermissionDenied),
            (Reason::InvalidArgument, Code::InvalidArgument),
        ];
        for (reason, code) in reasons {
            let status = turned_down(reason, "what went wrong");
            assert_eq!(status.code(), code, "{reason:?}");
            assert_eq!(status.message(), "what went wrong", "{reason:?}");
            assert_eq!(reason_of(&status), Some(reason), "{reason:?}");
        }
    }

    #[test]
    fn the_envelope_is_the_standard_one() {
        // What a status of this contract carries where the standard puts it.
        let status = turned_down(Reason::NotFound, "chat not found");
        let said = RpcStatus::decode(status.details()).expect("the envelope is whole");
        assert_eq!(said.code, i32::from(Code::NotFound));
        assert_eq!(said.message, "chat not found");
        assert_eq!(said.details.len(), 1);
        assert_eq!(said.details[0].type_url, DETAIL);
    }

    #[test]
    fn a_status_of_another_make_says_no_reason() {
        // Nothing answered, or the server said nothing beyond the code.
        assert_eq!(reason_of(&Status::unavailable("no route")), None);
        assert_eq!(
            reason_of(&Status::with_details(Code::NotFound, "x", vec![1].into())),
            None
        );
        // Details of the standard make, without this contract's.
        let other = Any {
            type_url: "type.googleapis.com/google.rpc.ErrorInfo".to_owned(),
            value: Vec::new(),
        };
        assert_eq!(reason_of(&carrying(Code::NotFound, vec![other])), None);
        // Said the way this contract does, with a number it was not built for.
        let later = Any {
            type_url: DETAIL.to_owned(),
            value: ErrorDetail { reason: 99 }.encode_to_vec(),
        };
        assert_eq!(reason_of(&carrying(Code::NotFound, vec![later])), None);
    }

    #[test]
    fn a_detail_without_a_reason_says_none() {
        let status = turned_down(Reason::Unspecified, "nothing in particular");
        assert_eq!(status.code(), Code::Unknown);
        assert_eq!(reason_of(&status), None);
    }
}
