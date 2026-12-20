use spider_proto::spider::v1::{Conversation, Message, event_envelope::Event};
use spider_server::auth::{AuthContext, RequestStamp};
use spider_server::mock::World;
use uuid::Uuid;

pub const MAIN: &str = "artek-2026";
pub const ME: &str = "pavel";
pub const LENA: &str = "lena";
pub const TIMUR: &str = "timur";
pub const MARINA: &str = "marina";
pub const DENIS: &str = "denis";
pub const CHATS: [&str; 9] = [
    "general",
    "announce",
    "design",
    "eng",
    "random",
    "dm-pavel-lena",
    "dm-pavel-timur",
    "dm-pavel-marina",
    "dm-pavel-denis",
];

pub fn signed_in(user: &str, workspace: &str) -> AuthContext {
    AuthContext {
        user_id: user.into(),
        workspace_id: workspace.into(),
        access_token: String::new(),
    }
}
pub fn me() -> AuthContext {
    signed_in(ME, MAIN)
}
pub fn seen(world: &World, viewer: &str, chat: &str) -> Conversation {
    let chat = world.conversation(chat).expect("a seeded chat");
    world.conversation_view(chat, viewer)
}
/// The flags, the counters and the cursor of `viewer` in the chat.
pub fn state(world: &World, viewer: &str, chat: &str) -> (bool, bool, u32, u32, u64) {
    let state = seen(world, viewer, chat).state.expect("the caller's state");
    (
        state.favorite,
        state.muted,
        state.unread_count,
        state.mention_count,
        state.last_read_server_sequence_id,
    )
}
pub fn told(world: &World, member: &str) -> Vec<Event> {
    world
        .events_after(member, 0)
        .events
        .iter()
        .filter_map(|envelope| envelope.event.clone())
        .collect()
}
pub fn root_of(world: &World, chat: &str, prefix: &str) -> Message {
    world
        .messages
        .iter()
        .find(|message| {
            message.conversation_id == chat
                && message.thread_root_id.is_empty()
                && message.text.starts_with(prefix)
        })
        .expect("a seeded message")
        .clone()
}
pub fn post(world: &mut World, chat: &str, thread: &str, text: &str) -> Message {
    world
        .send(&me(), chat, thread, "", text.to_owned())
        .expect("the message is posted")
        .message
}
/// Another member writes, the way one who is not at the keyboard would.
pub fn say(world: &mut World, member: &str, chat: &str, thread: &str, text: &str) {
    world
        .answer(member, chat, thread, text.to_owned())
        .expect("the message is posted");
}

/// The stamp of a request: the `number`-th request of the `session`-th run of the program.
pub fn stamped(session: u128, number: u64) -> RequestStamp {
    RequestStamp {
        session_id: Uuid::from_u128(session),
        client_sequence_id: number,
    }
}
