//! The rules of the world, as the client meets them: who sees what, what the
//! counters count, and what everybody is told.

use spider_proto::spider::v1::{
    Conversation, ConversationKind, Message, Preference, Reaction, event_envelope::Event,
};
use spider_server::auth::AuthContext;
use spider_server::error::Error;
use spider_server::mock::{World, world::now};

const MAIN: &str = "artek-2026";
const ME: &str = "pavel";
const LENA: &str = "lena";
const TIMUR: &str = "timur";
const MARINA: &str = "marina";
const DENIS: &str = "denis";

const CHATS: [&str; 9] = [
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

fn signed_in(user: &str, workspace: &str) -> AuthContext {
    AuthContext {
        user_id: user.into(),
        workspace_id: workspace.into(),
        access_token: String::new(),
    }
}

fn me() -> AuthContext {
    signed_in(ME, MAIN)
}

/// The chat as `viewer` sees it.
fn seen(world: &World, viewer: &str, chat: &str) -> Conversation {
    let chat = world.chat(chat).expect("a seeded chat");
    world.conversation(chat, viewer)
}

/// The flags, the counters and the cursor of `viewer` in the chat.
fn state(world: &World, viewer: &str, chat: &str) -> (bool, bool, u32, u32, u64) {
    let state = seen(world, viewer, chat).state.expect("the caller's state");
    (
        state.favorite,
        state.muted,
        state.unread_count,
        state.mention_count,
        state.last_read_seq,
    )
}

/// What `member` was told so far.
fn told(world: &World, member: &str) -> Vec<Event> {
    world
        .events_after(member, 0)
        .0
        .iter()
        .filter_map(|envelope| envelope.event.clone())
        .collect()
}

/// The top-level message of the chat whose text starts with `prefix`.
fn root_of(world: &World, chat: &str, prefix: &str) -> Message {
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

/// Pavel writes in the chat, or in the thread.
fn post(world: &mut World, chat: &str, thread: &str, text: &str) -> Message {
    world
        .send(&me(), chat, thread, "", text.to_owned())
        .expect("the message is posted")
        .0
}

/// Another member writes, the way one who is not at the keyboard would.
fn say(world: &mut World, member: &str, chat: &str, thread: &str, text: &str) {
    world
        .answer(member, chat, thread, text.to_owned())
        .expect("the message is posted");
}

#[test]
fn the_chats_carry_the_lists_and_flags_of_the_user() {
    let world = World::seeded(now());
    let mine = world.list_conversations(&me()).expect("a member");
    let ids: Vec<&str> = mine.iter().map(|chat| chat.id.as_str()).collect();
    assert_eq!(ids, CHATS);

    let eng = seen(&world, ME, "eng");
    assert_eq!(eng.kind, i32::from(ConversationKind::Channel));
    assert!(eng.is_private);
    assert_eq!(eng.member_ids, ["pavel", "timur", "ilya"]);
    assert_eq!(state(&world, ME, "eng"), (true, false, 0, 0, eng.last_seq));

    // How Pavel left things: two chats starred, announcements muted.
    let favorites: Vec<&str> = mine
        .iter()
        .filter(|chat| chat.state.as_ref().is_some_and(|state| state.favorite))
        .map(|chat| chat.id.as_str())
        .collect();
    assert_eq!(favorites, ["eng", "dm-pavel-lena"]);
    let muted: Vec<&str> = mine
        .iter()
        .filter(|chat| chat.state.as_ref().is_some_and(|state| state.muted))
        .map(|chat| chat.id.as_str())
        .collect();
    assert_eq!(muted, ["announce"]);
}

#[test]
fn a_direct_chat_is_named_after_whoever_is_on_the_other_end() {
    let world = World::seeded(now());
    let mine = seen(&world, ME, "dm-pavel-lena");
    assert_eq!(mine.kind, i32::from(ConversationKind::Direct));
    assert_eq!(mine.name, "Lena Mironova");
    assert_eq!(mine.topic, "Product Designer");
    assert_eq!(mine.partner_id, LENA);

    let hers = seen(&world, LENA, "dm-pavel-lena");
    assert_eq!(hers.name, "Pavel Sorokin");
    assert_eq!(hers.partner_id, ME);
}

#[test]
fn the_scope_belongs_to_the_workspace() {
    let world = World::seeded(now());
    assert_eq!(
        world.list_conversations(&signed_in(ME, "artek-lounge")),
        Err(Error::Forbidden)
    );
    let katya = world
        .list_conversations(&signed_in("katya", "artek-lounge"))
        .expect("a member of the lounge");
    assert_eq!(katya.len(), 1);
    let timur = world
        .list_conversations(&signed_in(TIMUR, "artek-lounge"))
        .expect("a member of the lounge");
    assert_eq!(timur.len(), 2);
    // The chat's log ends with its newest message; replies to threads wait
    // in their threads and are not counted.
    let newest = world
        .messages
        .iter()
        .filter(|message| message.conversation_id == "design" && message.thread_root_id.is_empty())
        .max_by_key(|message| message.created_ms)
        .expect("design has messages");
    let design = seen(&world, ME, "design");
    assert_eq!(design.last_seq, newest.seq);
    assert_eq!(design.last_message_at_ms, newest.created_ms);
    assert!(
        world
            .messages
            .iter()
            .any(|message| message.conversation_id == "design" && message.seq > design.last_seq),
        "a reply of the chat came after its newest message"
    );
}

#[test]
fn only_pavel_left_something_unread() {
    let world = World::seeded(now());
    for member in [LENA, TIMUR, MARINA, "olga"] {
        let theirs = world
            .list_conversations(&signed_in(member, MAIN))
            .expect("a member");
        assert!(!theirs.is_empty());
        for chat in theirs {
            let state = chat.state.expect("the caller's state");
            assert_eq!(
                (state.unread_count, state.mention_count),
                (0, 0),
                "{member} in {}",
                chat.id
            );
            assert_eq!(
                state.last_read_seq, chat.last_seq,
                "{member} read {} to the end",
                chat.id
            );
        }
    }
    for chat in CHATS {
        let (_, _, unread, _, _) = state(&world, ME, chat);
        // The direct chat with Lena up to her "Agreed", #random up to Olga's
        // invitation, #announce never.
        let expected = match chat {
            "dm-pavel-lena" => 1,
            "random" | "announce" => unread,
            _ => 0,
        };
        assert_eq!(unread, expected, "Pavel in {chat}");
        assert_eq!(
            unread > 0,
            matches!(chat, "random" | "announce" | "dm-pavel-lena")
        );
    }
}

#[test]
fn a_direct_chat_is_opened_once() {
    let mut world = World::seeded(now());
    let with_timur = world.open_direct(&me(), TIMUR).expect("a colleague");
    assert_eq!(with_timur.id, "dm-pavel-timur");

    let olga = signed_in("olga", MAIN);
    let first = world.open_direct(&olga, "katya").expect("a colleague");
    let again = world.open_direct(&olga, "katya").expect("a colleague");
    assert_eq!(first.id, "dm-katya-olga");
    assert_eq!(again.id, first.id);
    assert_eq!(first.name, "Katya Fadeeva");

    // Katya, too, is told of the chat with whoever opened it.
    let told_katya = told(&world, "katya");
    let opened = told_katya.iter().any(|event| {
        matches!(event, Event::ConversationUpdated(update)
            if update.conversation.as_ref().is_some_and(|chat| chat.id == "dm-katya-olga" && chat.name == "Olga Belova"))
    });
    assert!(opened, "{told_katya:?}");

    assert_eq!(
        world.open_direct(&olga, "nobody"),
        Err(Error::NotFound("member"))
    );
    assert_eq!(
        world.open_direct(&olga, "olga"),
        Err(Error::NotFound("member"))
    );
}

#[test]
fn preferences_are_set_for_one_user_only() {
    let mut world = World::seeded(now());
    let set = |world: &mut World, user: &str, chat: &str, preference, value| {
        world
            .set_preference(&signed_in(user, MAIN), chat, preference, value)
            .expect("a member of the chat")
    };
    set(&mut world, ME, "design", Preference::Favorite, true);
    set(&mut world, ME, "general", Preference::Muted, true);
    let to_the_end = |world: &World, chat: &str| seen(world, ME, chat).last_seq;
    assert_eq!(
        state(&world, ME, "design"),
        (true, false, 0, 0, to_the_end(&world, "design"))
    );
    assert_eq!(
        state(&world, ME, "general"),
        (false, true, 0, 0, to_the_end(&world, "general"))
    );
    assert_eq!(
        state(&world, LENA, "design"),
        (false, false, 0, 0, to_the_end(&world, "design"))
    );
    assert_eq!(
        state(&world, LENA, "general"),
        (false, false, 0, 0, to_the_end(&world, "general"))
    );

    set(&mut world, ME, "design", Preference::Favorite, false);
    assert!(!state(&world, ME, "design").0);
    assert_eq!(
        world.set_preference(&signed_in(DENIS, MAIN), "eng", Preference::Favorite, true),
        Err(Error::Forbidden)
    );
    // Pavel is told of each of his changes, Lena is not told of anything.
    assert_eq!(told(&world, ME).len(), 3);
    assert_eq!(told(&world, LENA).len(), 0);
    set(&mut world, ME, "design", Preference::Muted, true);
    assert_eq!(told(&world, ME).len(), 4);
    assert_eq!(told(&world, LENA).len(), 0);
}

#[test]
fn a_reply_joins_the_thread_of_its_root() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let reply = post(&mut world, "general", &root.id, "On it.");
    assert_eq!(reply.thread_root_id, root.id);
    assert!(reply.seq > root.seq);

    let after = root_of(&world, "general", "Moving the client");
    assert_eq!(after.reply_count, root.reply_count + 1);
    // Who replied, in the order of their first reply: Marina is already in
    // the thread, and the author of the root joins once they reply too.
    assert_eq!(after.reply_author_ids, ["marina", "pavel"]);
    assert_eq!(after.thread_last_reply_at_ms, reply.created_ms);

    // The reply waits in its thread: the chat itself is without it.
    let (chat, _) = world
        .list_messages(ME, "general", 0, 100)
        .expect("a member");
    assert!(chat.iter().all(|message| message.id != reply.id));
}

#[test]
fn my_message_leaves_my_counter_alone_and_raises_hers() {
    let mut world = World::seeded(now());
    post(&mut world, "general", "", "Standup in five.");
    assert_eq!(state(&world, ME, "general").2, 0);
    assert_eq!(state(&world, LENA, "general").2, 1);
}

#[test]
fn only_whoever_a_message_addresses_sees_a_mention() {
    let mut world = World::seeded(now());
    let ping = post(&mut world, "general", "", "<@timur> the build is red again");
    assert_eq!(ping.mention_user_ids, [TIMUR]);
    assert_eq!(state(&world, TIMUR, "general").2, 1);
    assert_eq!(state(&world, TIMUR, "general").3, 1);
    assert_eq!(state(&world, LENA, "general").2, 1);
    assert_eq!(state(&world, LENA, "general").3, 0);
}

#[test]
fn an_address_and_the_start_of_a_name_mention_nobody() {
    let mut world = World::seeded(now());
    let mail = post(
        &mut world,
        "general",
        "",
        "Write to timur@artek.example, please.",
    );
    let start = post(&mut world, "general", "", "@tim is late today");
    let name = post(&mut world, "general", "", "@Timur, any news?");
    assert!(mail.mention_user_ids.is_empty());
    assert!(start.mention_user_ids.is_empty());
    assert_eq!(name.mention_user_ids, [TIMUR]);
}

#[test]
fn reading_a_chat_clears_what_was_unread() {
    let mut world = World::seeded(now());
    assert_eq!(state(&world, ME, "dm-pavel-lena").2, 1);
    world
        .mark_read(ME, "dm-pavel-lena", "", u64::MAX)
        .expect("Pavel is in the chat");
    let (_, _, unread, mentions, last_read) = state(&world, ME, "dm-pavel-lena");
    assert_eq!((unread, mentions), (0, 0));
    assert_eq!(last_read, seen(&world, ME, "dm-pavel-lena").last_seq);

    // And he is told of it.
    let last = told(&world, ME).pop().expect("Pavel is told");
    let Event::ConversationUpdated(update) = last else {
        panic!("a conversation update, got {last:?}");
    };
    let chat = update.conversation.expect("the chat");
    assert_eq!(chat.id, "dm-pavel-lena");
    assert_eq!(chat.state.expect("his").unread_count, 0);
}

#[test]
fn ten_new_messages_are_counted_as_ten() {
    let mut world = World::seeded(now());
    for round in 1..=10 {
        say(
            &mut world,
            MARINA,
            "general",
            "",
            &format!("Update number {round}."),
        );
    }
    assert_eq!(state(&world, ME, "general").2, 10);
    world
        .mark_read(ME, "general", "", u64::MAX)
        .expect("Pavel is in the chat");
    assert_eq!(state(&world, ME, "general").2, 0);
    // A cursor never moves back.
    world
        .mark_read(ME, "general", "", 1)
        .expect("Pavel is in the chat");
    assert_eq!(state(&world, ME, "general").2, 0);
}

#[test]
fn a_channel_message_waits_for_the_last_member_to_read_it() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "eng", "", "Anyone around for the deploy?");
    assert_eq!(mine.recipient_ids, ["ilya", "timur"]);
    assert!(
        receipts_of(&world, ME)
            .iter()
            .all(|(_, up_to)| *up_to < mine.seq)
    );

    world
        .mark_read(TIMUR, "eng", "", mine.seq)
        .expect("a member");
    assert!(receipts_of(&world, ME).contains(&(TIMUR.to_owned(), mine.seq)));
    assert!(!receipts_of(&world, ME).contains(&("ilya".to_owned(), mine.seq)));
    world
        .mark_read("ilya", "eng", "", mine.seq)
        .expect("a member");
    assert!(receipts_of(&world, ME).contains(&("ilya".to_owned(), mine.seq)));
}

#[test]
fn a_snapshot_speaks_only_of_the_workspace_it_is_asked_in() {
    const LOUNGE: &str = "artek-lounge";
    const IN_THE_LOUNGE: &str = "cafe";
    let mut world = World::seeded(now());
    // Timur read the chat of the lounge, which Lena is in as well.
    world
        .mark_read(TIMUR, IN_THE_LOUNGE, "", u64::MAX)
        .expect("Timur is in the chat");

    // There it is told of. In the other workspace Lena is in the chat is
    // not among hers — and so its marks are not among the marks either: the
    // snapshot has to agree with itself.
    let lounge = world.snapshot(&signed_in(LENA, LOUNGE));
    assert!(
        lounge
            .receipts
            .iter()
            .any(|receipt| receipt.conversation_id == IN_THE_LOUNGE)
    );
    let main = world.snapshot(&signed_in(LENA, MAIN));
    let chats: Vec<&str> = main
        .conversations
        .iter()
        .map(|chat| chat.id.as_str())
        .collect();
    assert!(!chats.contains(&IN_THE_LOUNGE));
    assert!(
        main.receipts
            .iter()
            .all(|receipt| chats.contains(&receipt.conversation_id.as_str())),
        "a mark of a chat that is not listed: {:?}",
        main.receipts
    );
}

/// How far everybody read, in the order Pavel was told.
fn receipts_of(world: &World, member: &str) -> Vec<(String, u64)> {
    told(world, member)
        .into_iter()
        .filter_map(|event| match event {
            Event::ReadReceipt(receipt) => Some((receipt.member_id, receipt.up_to_seq)),
            _ => None,
        })
        .collect()
}

#[test]
fn only_the_author_sees_who_a_message_is_for() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "eng", "", "Checking the receipts.");
    assert_eq!(mine.recipient_ids, ["ilya", "timur"]);
    assert_eq!(mine.client_message_id, "");

    let for_timur = world.list_messages(TIMUR, "eng", 0, 1).expect("a member").0;
    assert_eq!(for_timur[0].id, mine.id);
    assert!(for_timur[0].recipient_ids.is_empty());
}

#[test]
fn a_reply_in_a_channel_thread_badges_the_thread_not_the_channel() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    say(
        &mut world,
        MARINA,
        "general",
        &root.id,
        "Filed an issue for the netbooks.",
    );
    assert_eq!(state(&world, ME, "general").2, 0);
    assert_eq!(world.unread_replies(ME, &root.id), 1);

    // The root is told again, with the badge on it.
    let badges: Vec<(String, u32, u32)> = told(&world, ME)
        .into_iter()
        .filter_map(|event| match event {
            Event::MessageUpdated(update) => update.message,
            _ => None,
        })
        .map(|message| (message.id, message.reply_count, message.unread_replies))
        .collect();
    assert_eq!(badges, [(root.id, root.reply_count + 1, 1)]);
}

#[test]
fn only_who_takes_part_in_a_thread_gets_its_badge() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    say(
        &mut world,
        MARINA,
        "general",
        &root.id,
        "Filed an issue for the netbooks.",
    );
    assert_eq!(world.unread_replies(ME, &root.id), 1);
    assert_eq!(world.unread_replies(LENA, &root.id), 0);
    assert_eq!(world.unread_replies(DENIS, &root.id), 0);
}

#[test]
fn reading_the_channel_leaves_the_thread_badged() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    say(
        &mut world,
        MARINA,
        "general",
        &root.id,
        "Filed an issue for the netbooks.",
    );
    let random_before = state(&world, ME, "random");

    world
        .mark_read(ME, "general", "", u64::MAX)
        .expect("a member");
    assert_eq!(world.unread_replies(ME, &root.id), 1);
    // The rest of the chat stays as it was.
    assert_eq!(state(&world, ME, "random"), random_before);

    world
        .mark_read(ME, "general", &root.id, u64::MAX)
        .expect("the thread of his message");
    assert_eq!(world.unread_replies(ME, &root.id), 0);
    assert_eq!(state(&world, ME, "random"), random_before);
}

#[test]
fn a_reply_that_mentions_me_stays_a_mention_until_i_read_the_thread() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let before = state(&world, ME, "general").3;
    say(
        &mut world,
        MARINA,
        "general",
        &root.id,
        "<@pavel> could you look at the netbooks?",
    );
    assert_eq!(state(&world, ME, "general").3, before + 1);
    world
        .mark_read(ME, "general", "", u64::MAX)
        .expect("a member");
    assert_eq!(state(&world, ME, "general").3, before + 1);
    world
        .mark_read(ME, "general", &root.id, u64::MAX)
        .expect("the thread of his message");
    assert_eq!(state(&world, ME, "general").3, before);
}

#[test]
fn a_thread_in_a_direct_chat_stays_out_of_the_chat_counter() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "dm-pavel-lena", "Coffee at 15:00");
    world
        .mark_read(ME, "dm-pavel-lena", "", u64::MAX)
        .expect("Pavel is in the chat");
    post(&mut world, "dm-pavel-lena", &root.id, "15:00 works for me.");
    say(
        &mut world,
        LENA,
        "dm-pavel-lena",
        &root.id,
        "Or 16:00, if that suits you.",
    );
    // The reply is for the thread Pavel takes part in, not for the chat.
    assert_eq!(state(&world, ME, "dm-pavel-lena").2, 0);
    assert_eq!(world.unread_replies(ME, &root.id), 1);
}

#[test]
fn my_own_typing_is_not_shown_to_me() {
    let mut world = World::seeded(now());
    world
        .typing(ME, "general", "", now() + 6000)
        .expect("a member");
    let typers_of = |member: &str| {
        told(&world, member)
            .into_iter()
            .filter(|event| matches!(event, Event::Typing(_)))
            .count()
    };
    assert_eq!(typers_of(ME), 0);
    assert_eq!(typers_of(LENA), 1);
    assert_eq!(typers_of(DENIS), 1);
}

#[test]
fn typing_in_a_thread_is_not_typing_in_the_channel() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let until = now() + 6000;
    world
        .typing(ME, "general", &root.id, until)
        .expect("a member");
    let Some(Event::Typing(typing)) = told(&world, LENA).pop() else {
        panic!("Lena is told that Pavel is typing");
    };
    assert_eq!(typing.thread_root_id, root.id);
    assert_eq!(typing.member_id, ME);
    assert_eq!(typing.until_ms, until);
    assert_eq!(
        world.typing(ME, "general", "no-such-message", 0),
        Err(Error::NotFound("message"))
    );
}

#[test]
fn a_member_of_another_chat_may_not_read_it() {
    let mut world = World::seeded(now());
    assert_eq!(
        world.list_messages(DENIS, "eng", 0, 30),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.mark_read(DENIS, "eng", "", u64::MAX),
        Err(Error::Forbidden)
    );
    assert_eq!(world.typing(DENIS, "eng", "", 0), Err(Error::Forbidden));
    assert_eq!(
        world.list_messages(ME, "cafe", 0, 30),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.list_messages(ME, "no-such-chat", 0, 30),
        Err(Error::NotFound("chat"))
    );
}

#[test]
fn only_the_author_edits_or_deletes() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let marina = signed_in(MARINA, MAIN);
    assert_eq!(
        world.edit_message(&marina, &root.id, "Mine now.".to_owned()),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.delete_message(&marina, &root.id),
        Err(Error::Forbidden)
    );
}

#[test]
fn an_edited_message_is_told_to_everybody() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Standup at five.");
    let edited = world
        .edit_message(&me(), &mine.id, "Standup at **5:15**.".to_owned())
        .expect("the author");
    assert_eq!(edited.text, "Standup at **5:15**.");
    assert!(edited.edited_ms >= edited.created_ms);

    let edits_of = |member: &str| {
        told(&world, member)
            .into_iter()
            .filter_map(|event| match event {
                Event::MessageUpdated(update) => update.message.map(|message| message.text),
                _ => None,
            })
            .collect::<Vec<String>>()
    };
    assert_eq!(edits_of(LENA), ["Standup at **5:15**."]);
    assert_eq!(edits_of(ME), ["Standup at **5:15**."]);
}

#[test]
fn a_deleted_message_keeps_its_place() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Written too soon.");
    world.delete_message(&me(), &mine.id).expect("the author");
    let (after, _) = world
        .list_messages(LENA, "general", 0, 100)
        .expect("a member");
    let last = after.last().expect("the message is still there");
    assert_eq!(last.id, mine.id);
    assert_eq!(last.seq, mine.seq);
    assert!(last.deleted);
    assert!(last.text.is_empty());

    assert!(told(&world, LENA).into_iter().any(
        |event| matches!(event, Event::MessageDeleted(deleted) if deleted.id == mine.id && deleted.seq == mine.seq)
    ));
}

#[test]
fn a_reaction_is_set_not_toggled() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Release is out.");
    let react = |world: &mut World, active| {
        world
            .set_reaction(LENA, &mine.id, "🔥", active)
            .expect("a member")
    };
    react(&mut world, true);
    react(&mut world, true);
    let reactions = |world: &World| {
        world
            .presented(&mine.id, ME)
            .expect("the message")
            .reactions
    };
    assert_eq!(
        reactions(&world),
        [Reaction {
            emoji: "🔥".to_owned(),
            user_ids: vec![LENA.to_owned()],
        }]
    );
    react(&mut world, false);
    assert!(reactions(&world).is_empty());

    // Whoever is not in the chat does not react in it.
    let private = post(&mut world, "eng", "", "Private note.");
    assert_eq!(
        world.set_reaction(LENA, &private.id, "🔥", true),
        Err(Error::Forbidden)
    );
    let told: Vec<bool> = told(&world, ME)
        .into_iter()
        .filter_map(|event| match event {
            Event::ReactionSet(set) => Some(set.active),
            _ => None,
        })
        .collect();
    assert_eq!(told, [true, true, false]);
}

#[test]
fn repeating_a_send_with_the_same_key_makes_one_message() {
    let mut world = World::seeded(now());
    let before = world.messages.len();
    let send = |world: &mut World| {
        world
            .send(
                &me(),
                "general",
                "",
                "one-key",
                "Pressed Enter twice.".to_owned(),
            )
            .expect("the message is posted")
            .0
    };
    let first = send(&mut world);
    let again = send(&mut world);
    assert_eq!(first.id, again.id);
    assert_eq!(world.messages.len(), before + 1);
}

#[test]
fn pages_of_history_go_oldest_first_and_say_whether_more_wait() {
    let world = World::seeded(now());
    let (newest, has_more) = world.list_messages(ME, "general", 0, 2).expect("a member");
    assert!(has_more);
    assert_eq!(newest.len(), 2);
    assert!(newest[0].seq < newest[1].seq);
    let (older, has_more) = world
        .list_messages(ME, "general", newest[0].seq, 100)
        .expect("a member");
    assert!(!has_more);
    assert!(older.last().expect("the page before").seq < newest[0].seq);
    // Only the chat itself: replies wait in their threads.
    assert!(
        older
            .iter()
            .all(|message| message.thread_root_id.is_empty())
    );
    // No page is larger than the caller asked for.
    let (whole, _) = world.list_messages(ME, "general", 0, 3).expect("a member");
    assert_eq!(whole.len(), 3);
}

#[test]
fn replies_are_listed_under_their_root() {
    let world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let (shown, replies, has_more) = world.list_replies(ME, &root.id, 0, 30).expect("a member");
    assert_eq!(shown.id, root.id);
    assert!(!has_more);
    assert_eq!(replies.len(), 2);
    assert!(replies.iter().all(|reply| reply.thread_root_id == root.id));
    assert_eq!(
        world.list_replies(ME, &replies[0].id, 0, 30),
        Err(Error::InvalidArgument("a reply starts no thread"))
    );
}
