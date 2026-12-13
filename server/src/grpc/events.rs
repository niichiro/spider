//! The `Events` service: everything that happens to the caller, in order, for
//! as long as the call lives.

use std::{
    pin::Pin,
    task::{Context, Poll},
};

use spider_proto::spider::v1::{EventEnvelope, StreamEventsRequest, events_server::Events};
use tokio::sync::{mpsc, watch};
use tokio_stream::{Stream, wrappers::ReceiverStream};
use tonic::{Request, Response, Status};

use super::caller;
use crate::App;
use crate::mock::world::Subscription;

/// How many events may wait for a slow reader before it has to make room.
const QUEUE: usize = 64;

pub type EventStream = Pin<Box<dyn Stream<Item = Result<EventEnvelope, Status>> + Send + 'static>>;

pub struct EventsApi {
    pub(super) app: App,
}

#[tonic::async_trait]
impl Events for EventsApi {
    type StreamEventsStream = EventStream;

    async fn stream_events(
        &self,
        request: Request<StreamEventsRequest>,
    ) -> Result<Response<Self::StreamEventsStream>, Status> {
        let caller = caller(&request)?;
        let after_seq = request.into_inner().after_seq;
        let Subscription {
            changed,
            start,
            from_snapshot,
            id,
        } = self.app.subscribe(&caller, after_seq);
        if !from_snapshot {
            // The replay ends with a mark: a stream that has nothing to
            // replay would otherwise not say so.
            self.app.caught_up(&caller.user_id);
        }
        let (sender, receiver) = mpsc::channel(QUEUE);
        let pump = tokio::spawn(pump(
            self.app.clone(),
            caller.user_id.clone(),
            start,
            changed,
            sender,
        ));
        let mut live = Live {
            events: ReceiverStream::new(receiver),
            app: self.app.clone(),
            member: caller.user_id,
            id,
            pump: None,
        };
        live.pump = Some(pump.abort_handle());
        Ok(Response::new(Box::pin(live)))
    }
}

/// Reads what comes for the member and hands it to whoever reads the stream.
/// It only ever waits for something to come: that nobody reads any more is
/// noticed by [`Live`], which is what the reader holds.
async fn pump(
    app: App,
    member: String,
    mut position: u64,
    mut changed: watch::Receiver<u64>,
    sender: mpsc::Sender<Result<EventEnvelope, Status>>,
) {
    loop {
        let (events, lost) = app.events_after(&member, position);
        if lost {
            // Told in the stream itself, so that the client has one way
            // back: start over.
            position = app.resync(&member) - 1;
            continue;
        }
        let mut open = true;
        for event in events {
            open = sender.send(Ok((*event).clone())).await.is_ok();
            if !open {
                break;
            }
            position = event.seq;
        }
        if !open || changed.changed().await.is_err() {
            break;
        }
    }
}

/// A member's stream on its way out. However it ends — the client closed
/// it, or the connection did — the member is away from the keyboard from
/// then on, and nothing is read for the stream any more.
struct Live {
    events: ReceiverStream<Result<EventEnvelope, Status>>,
    app: App,
    member: String,
    id: u64,
    pump: Option<tokio::task::AbortHandle>,
}

impl Stream for Live {
    type Item = Result<EventEnvelope, Status>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.events).poll_next(cx)
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.app.stream_closed(&self.member, self.id);
        if let Some(pump) = &self.pump {
            pump.abort();
        }
    }
}
