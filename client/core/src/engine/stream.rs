//! The task behind the stream: it opens the stream and hands what comes
//! over it to the core, which never waits on it.

use std::sync::Arc;

use spider_proto::spider::v1;
use tokio::sync::mpsc::UnboundedSender;
use tokio_stream::StreamExt;

use crate::port::{Failure, Remote};

/// What the task hands over to the core.
pub(super) enum FromStream {
    /// The server took the call.
    Open,
    Event(Box<v1::EventEnvelope>),
    /// The stream ended: with what went wrong, when anything did.
    Ended(Option<Failure>),
}

/// Opens the member's stream and hands over what comes on it, until it ends
/// or the task is stopped.
pub(super) async fn pump<R: Remote>(
    remote: Arc<R>,
    token: String,
    after_seq: u64,
    to_core: UnboundedSender<FromStream>,
) {
    let events = match remote.events(&token, after_seq).await {
        Ok(events) => events,
        Err(failure) => {
            let _ = to_core.send(FromStream::Ended(Some(failure)));
            return;
        }
    };
    let mut events = std::pin::pin!(events);
    if to_core.send(FromStream::Open).is_err() {
        return;
    }
    loop {
        let next = match events.next().await {
            Some(Ok(envelope)) => FromStream::Event(Box::new(envelope)),
            Some(Err(failure)) => FromStream::Ended(Some(failure)),
            None => FromStream::Ended(None),
        };
        // Whoever stopped listening hears nothing more.
        let ended = matches!(next, FromStream::Ended(_));
        if to_core.send(next).is_err() || ended {
            return;
        }
    }
}
