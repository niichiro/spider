//! Tells the services who is calling. The layer puts the context of a valid
//! `Bearer` token into the request and lets everything through: a service
//! that needs a caller asks for it with [`require`], so that the few calls
//! that are open to anybody stay simple.

use std::sync::Arc;
use std::task::{Context, Poll};

use axum::http::{Request, header::AUTHORIZATION};
use tower::{Layer, Service};

use super::{AuthContext, Sessions};
use crate::error::Error;

#[derive(Clone)]
pub struct AuthLayer {
    sessions: Arc<Sessions>,
}

impl AuthLayer {
    pub fn new(sessions: Arc<Sessions>) -> Self {
        Self { sessions }
    }
}

impl<S> Layer<S> for AuthLayer {
    type Service = AuthService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        AuthService {
            inner,
            sessions: self.sessions.clone(),
        }
    }
}

#[derive(Clone)]
pub struct AuthService<S> {
    inner: S,
    sessions: Arc<Sessions>,
}

impl<S, B> Service<Request<B>> for AuthService<S>
where
    S: Service<Request<B>>,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = S::Future;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, mut request: Request<B>) -> Self::Future {
        if let Some(context) = bearer(&request).and_then(|token| self.sessions.authenticate(token))
        {
            request.extensions_mut().insert(context);
        }
        self.inner.call(request)
    }
}

/// Who makes the call; a call without a live session does not get further.
pub fn require<T>(request: &tonic::Request<T>) -> Result<&AuthContext, Error> {
    request
        .extensions()
        .get::<AuthContext>()
        .ok_or(Error::Unauthenticated)
}

/// The token of an `Authorization: Bearer …` header.
fn bearer<B>(request: &Request<B>) -> Option<&str> {
    request
        .headers()
        .get(AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderValue, Request};

    use super::bearer;

    fn request(value: Option<&[u8]>) -> Request<()> {
        let mut request = Request::builder();
        if let Some(value) = value {
            request = request.header(
                "authorization",
                HeaderValue::from_bytes(value).expect("a header value"),
            );
        }
        request.body(()).expect("a request")
    }

    #[test]
    fn only_what_says_bearer_is_a_token() {
        assert_eq!(bearer(&request(Some(b"Bearer sat_1"))), Some("sat_1"));
        assert_eq!(bearer(&request(Some(b"bearer sat_1"))), None);
        assert_eq!(bearer(&request(Some(b"Basic sat_1"))), None);
        assert_eq!(bearer(&request(None)), None);
    }

    #[test]
    fn a_header_that_is_no_text_is_no_token() {
        assert_eq!(bearer(&request(Some(b"Bearer \xff"))), None);
    }
}
