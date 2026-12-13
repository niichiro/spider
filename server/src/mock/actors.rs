//! The members nobody plays for real take the messages that reach them as
//! people would: they read, and whoever a message addresses starts typing and
//! answers. Each pause is taken from the moment the message arrived.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::sleep;

use super::world::{Millis, Play, now};
use crate::State;

/// A member reads a message this long after it reached them.
const READ_AFTER: Duration = Duration::from_millis(2500);
/// Whoever answers starts typing this long after the message, and answers
/// this long after it.
const TYPING_AFTER: Duration = Duration::from_millis(1000);
const ANSWER_AFTER: Duration = Duration::from_millis(4000);

/// Sets the members playing; every member plays on their own.
pub fn perform(state: Arc<State>, plays: Vec<Play>) {
    for play in plays {
        let state = state.clone();
        tokio::spawn(async move { play_out(state, play).await });
    }
}

async fn play_out(state: Arc<State>, play: Play) {
    // Whoever answers types first, and stops the moment the answer lands.
    if let Some(answer) = &play.answer {
        sleep(TYPING_AFTER).await;
        let thread = answer.thread_root_id.clone().unwrap_or_default();
        let until = now() + millis(ANSWER_AFTER - TYPING_AFTER);
        let _ = state.with_world(|world| world.typing(&play.member, &play.chat, &thread, until));
        sleep(READ_AFTER - TYPING_AFTER).await;
    } else {
        sleep(READ_AFTER).await;
    }
    let _ = state.with_world(|world| {
        world.mark_read(
            &play.member,
            &play.chat,
            &play.thread_root_id,
            play.up_to_seq,
        )
    });
    let Some(answer) = play.answer else {
        return;
    };
    sleep(ANSWER_AFTER - READ_AFTER).await;
    let thread = answer.thread_root_id.unwrap_or_default();
    let Ok(plays) =
        state.with_world(|world| world.answer(&play.member, &play.chat, &thread, answer.text))
    else {
        return;
    };
    perform(state, plays);
}

fn millis(duration: Duration) -> Millis {
    i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
}
