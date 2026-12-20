use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

use axum::extract::Request;
use tokio::sync::watch;
use tower::{Layer, Service};

/// An answer the server can be told to hold back, so that a client is seen while it waits for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// The world has the message; its author is not told of it.
    Message,
    Workspaces,
    /// The sign-out waits to be made: the session lives until the answer goes.
    SignOut,
    /// The direct chat is made; the member who asked for it is not told of it.
    OpenDirect,
}

/// When a held call waits.
#[derive(Clone, Copy)]
enum Moment {
    /// Before it is made: nothing of it has happened yet.
    Before,
    /// After it was made: only the answer waits.
    After,
}

/// Of every answer that can be held: the call it answers, and when that call waits.
const HELD: [(Held, &str, Moment); 4] = [
    (
        Held::Workspaces,
        "/spider.v1.Auth/ListWorkspaces",
        Moment::Before,
    ),
    (Held::SignOut, "/spider.v1.Auth/SignOut", Moment::Before),
    (
        Held::OpenDirect,
        "/spider.v1.Conversations/OpenDirect",
        Moment::After,
    ),
    (
        Held::Message,
        "/spider.v1.Messages/SendMessage",
        Moment::After,
    ),
];

/// What answers are held back. Laid over the router of the server as a layer.
#[derive(Clone)]
pub struct Holds {
    held: watch::Sender<Vec<Held>>,
}

impl Default for Holds {
    fn default() -> Self {
        Self {
            held: watch::channel(Vec::new()).0,
        }
    }
}

impl Holds {
    /// From now on this kind of answer waits until it is let go. The world is
    /// not held meanwhile: what others do goes on.
    pub fn hold(&self, answer: Held) {
        self.held.send_if_modified(|held| {
            if held.contains(&answer) {
                return false;
            }
            held.push(answer);
            true
        });
    }

    pub fn release(&self, answer: Held) {
        self.held.send_if_modified(|held| {
            let was = held.contains(&answer);
            held.retain(|one| *one != answer);
            was
        });
    }

    /// The held answer to the call at `path`, and when the call waits.
    fn waiting_for(&self, path: &str) -> Option<(Held, Moment)> {
        let (answer, moment) = HELD
            .iter()
            .find(|(_, call, _)| *call == path)
            .map(|(answer, _, moment)| (*answer, *moment))?;
        self.held
            .borrow()
            .contains(&answer)
            .then_some((answer, moment))
    }

    async fn wait_for_release(&self, answer: Held) {
        let mut held = self.held.subscribe();
        while held.borrow_and_update().contains(&answer) {
            if held.changed().await.is_err() {
                return;
            }
        }
    }
}

impl<S> Layer<S> for Holds {
    type Service = HeldBack<S>;

    fn layer(&self, inner: S) -> Self::Service {
        HeldBack {
            inner,
            holds: self.clone(),
        }
    }
}

/// The service of the server, with the held answers held back.
#[derive(Clone)]
pub struct HeldBack<S> {
    inner: S,
    holds: Holds,
}

impl<S> Service<Request> for HeldBack<S>
where
    S: Service<Request> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Response: Send,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<S::Response, S::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        let waiting = self.holds.waiting_for(request.uri().path());
        // The call outlives this borrow of the service: it goes with a clone of it.
        let clone = self.inner.clone();
        let mut inner = std::mem::replace(&mut self.inner, clone);
        let holds = self.holds.clone();
        Box::pin(async move {
            if let Some((answer, Moment::Before)) = waiting {
                holds.wait_for_release(answer).await;
            }
            let response = inner.call(request).await?;
            if let Some((answer, Moment::After)) = waiting {
                holds.wait_for_release(answer).await;
            }
            Ok(response)
        })
    }
}
