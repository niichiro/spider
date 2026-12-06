use super::seed::{LOUNGE, MAIN};
use super::{ANSWER, DELIVERY, MockBackend, READING, TYPING, TYPING_WINDOW};
use crate::backend::{Backend, SignInError};
use crate::model::{ConversationKind, Delivery, Message, Preference, Session, Timestamp};

const ME: &str = "pavel";
const MY_EMAIL: &str = "pavel@artek.example";
const LENA: &str = "lena";
const TIMUR: &str = "timur";

/// A fixed moment; the seed lays its history in the days before it.
const NOW: Timestamp = Timestamp::from_millis(1_800_000_000_000);

fn signed_in() -> (MockBackend, Session) {
    let backend = MockBackend::new();
    let session = backend.sign_in(MAIN, MY_EMAIL).expect("in scope");
    (backend, session)
}

/// Signed in as Pavel, with time standing still: it moves only by `advance`.
fn standing_still() -> (MockBackend, Session) {
    let backend = MockBackend::frozen(NOW);
    let session = backend.sign_in(MAIN, MY_EMAIL).expect("in scope");
    (backend, session)
}

fn chat_id(backend: &MockBackend, session: &Session, name: &str) -> String {
    backend
        .conversations(&session.workspace_id, &session.user_id)
        .into_iter()
        .find(|conversation| conversation.name == name)
        .map(|conversation| conversation.id)
        .expect("seeded chat")
}

/// Pavel has the direct chat with Lena open and has just written in it:
/// (backend, chat, message).
fn asked_lena() -> (MockBackend, String, Message) {
    let (mut backend, session) = standing_still();
    let chat = chat_id(&backend, &session, "Lena Mironova");
    backend.mark_read(ME, &chat);
    let sent = backend.send(&chat, None, ME, "Are the receipts in?".into());
    (backend, chat, sent)
}

/// How far the message got, as Pavel's.
fn status_of(backend: &MockBackend, id: &str) -> Option<Delivery> {
    backend
        .message(id)
        .expect("the message is there")
        .delivery(ME)
}

fn read_by(backend: &MockBackend, id: &str) -> Vec<String> {
    backend.message(id).expect("the message is there").read_by
}

/// What `user` has not read in the chat: messages, and how many of all that
/// is unread address them.
fn unread_for(backend: &MockBackend, chat: &str, user: &str) -> (u32, u32) {
    backend
        .conversations(MAIN, user)
        .into_iter()
        .find(|conversation| conversation.id == chat)
        .map(|conversation| (conversation.unread, conversation.mentions))
        .expect("seeded chat")
}

/// The seeded message of the chat that carries `emoji`: the root of a thread.
fn root_with(backend: &MockBackend, chat: &str, emoji: &str) -> Message {
    backend
        .history(chat)
        .into_iter()
        .find(|message| {
            message
                .reactions
                .iter()
                .any(|reaction| reaction.emoji == emoji)
        })
        .expect("a seeded root")
}

/// Who read a message, or who it is for, with Pavel left out of it.
fn but_me(readers: &[String]) -> Vec<&String> {
    readers
        .iter()
        .filter(|reader| reader.as_str() != ME)
        .collect()
}

/// Who is typing in the chat, or in the thread, as Pavel sees it.
fn typing_in(backend: &MockBackend, chat: &str, thread: Option<&str>) -> Vec<String> {
    backend
        .typing(ME, chat, thread)
        .into_iter()
        .map(|member| member.id)
        .collect()
}

fn authors(messages: &[Message]) -> Vec<&str> {
    messages
        .iter()
        .map(|message| message.author_id.as_str())
        .collect()
}

#[test]
fn an_email_in_the_scope_enters_its_workspace() {
    let backend = MockBackend::new();
    let session = backend
        .sign_in(MAIN, " Lena@artek.example ")
        .expect("in scope");
    assert_eq!(session.user_id, LENA);
    assert_eq!(session.workspace_id, MAIN);
}

#[test]
fn an_email_outside_the_scope_is_turned_away() {
    let backend = MockBackend::new();
    let error = backend.sign_in(MAIN, "guest@artek.example").unwrap_err();
    assert_eq!(
        error,
        SignInError::NotMember {
            email: "guest@artek.example".into(),
            workspace: MAIN.into()
        }
    );
}

#[test]
fn the_scope_belongs_to_the_workspace() {
    let backend = MockBackend::new();
    assert!(matches!(
        backend.sign_in(LOUNGE, MY_EMAIL),
        Err(SignInError::NotMember { .. })
    ));
    let session = backend
        .sign_in(LOUNGE, "lena@artek.example")
        .expect("lena is in the lounge");
    assert_eq!(session.workspace_id, LOUNGE);
    let names: Vec<String> = backend
        .conversations(LOUNGE, LENA)
        .into_iter()
        .map(|conversation| conversation.name)
        .collect();
    assert_eq!(names, ["cafe", "Timur Aliyev"]);
}

#[test]
fn unknown_workspaces_and_malformed_addresses_are_rejected() {
    let backend = MockBackend::new();
    assert_eq!(
        backend.sign_in("nope", MY_EMAIL).unwrap_err(),
        SignInError::UnknownWorkspace("nope".into())
    );
    assert_eq!(
        backend.sign_in(MAIN, "not-an-email").unwrap_err(),
        SignInError::InvalidEmail("not-an-email".into())
    );
}

#[test]
fn conversations_carry_the_lists_and_flags_of_the_user() {
    let (backend, session) = signed_in();
    let list = backend.conversations(&session.workspace_id, ME);

    let channels: Vec<&str> = list
        .iter()
        .filter(|c| c.kind == ConversationKind::Channel)
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(channels, ["announce", "design", "eng", "general", "random"]);

    let favorites: Vec<&str> = list
        .iter()
        .filter(|c| c.favorite)
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(favorites, ["eng", "dm-pavel-lena"]);

    let find = |name: &str| list.iter().find(|c| c.name == name).expect("chat");
    assert!(find("announce").muted);
    assert_eq!((find("random").unread, find("random").mentions), (3, 1));
    let lena = find("Lena Mironova");
    assert_eq!(
        (lena.kind, lena.partner_id.as_deref(), lena.topic.as_str()),
        (ConversationKind::Direct, Some(LENA), "Product Designer")
    );
    assert!(find("eng").is_private);
}

#[test]
fn preferences_are_set_for_one_user_only() {
    let (mut backend, session) = signed_in();
    let (general, random) = (
        chat_id(&backend, &session, "general"),
        chat_id(&backend, &session, "random"),
    );
    backend.set_preference(ME, &random, Preference::Favorite, true);
    backend.set_preference(ME, &general, Preference::Muted, true);

    let flags_of = |user: &str, name: &str| {
        backend
            .conversations(&session.workspace_id, user)
            .into_iter()
            .find(|c| c.name == name)
            .map(|c| (c.favorite, c.muted))
    };
    assert_eq!(flags_of(ME, "random"), Some((true, false)));
    assert_eq!(flags_of(ME, "general"), Some((false, true)));
    assert_eq!(flags_of(LENA, "random"), Some((false, false)));
    assert_eq!(flags_of(LENA, "general"), Some((false, false)));
}

#[test]
fn a_reply_joins_the_thread_of_its_root() {
    let (mut backend, session) = signed_in();
    let general = chat_id(&backend, &session, "general");
    let root = root_with(&backend, &general, "👍");

    let reply = backend.send(&general, Some(&root.id), ME, "On it.".into());
    assert_eq!(reply.thread_root_id.as_deref(), Some(root.id.as_str()));
    let replies = backend.thread(&root.id);
    assert_eq!(replies.len(), 3);
    assert_eq!(replies.last().map(|m| m.text.as_str()), Some("On it."));
    // It is a reply, not a new line in the channel.
    assert!(
        !backend
            .history(&general)
            .iter()
            .any(|m| m.id == reply.id && m.thread_root_id.is_none())
    );
}

#[test]
fn the_names_a_at_grows_into_are_the_members_of_the_chat() {
    let (backend, session) = signed_in();
    let names_in = |name: &str| -> Vec<String> {
        let id = chat_id(&backend, &session, name);
        backend
            .mention_candidates(&id)
            .into_iter()
            .map(|member| member.id)
            .collect()
    };
    assert_eq!(names_in("eng"), ["pavel", TIMUR, "ilya"]);
    assert_eq!(names_in("general").len(), 9);
    // A direct chat already addresses the only other person in it.
    assert!(names_in("Lena Mironova").is_empty());
    assert!(backend.mention_candidates("nope").is_empty());
}

#[test]
fn a_direct_chat_is_named_after_whoever_is_on_the_other_end() {
    let (backend, _session) = standing_still();
    let mine = backend.conversations(MAIN, LENA);
    let with_pavel = mine
        .iter()
        .find(|conversation| conversation.id == "dm-pavel-lena")
        .expect("the seeded chat");
    assert_eq!(
        (with_pavel.name.as_str(), with_pavel.partner_id.as_deref()),
        ("Pavel Sorokin", Some(ME))
    );
    let names: Vec<&str> = mine
        .iter()
        .filter(|conversation| conversation.kind == ConversationKind::Direct)
        .map(|conversation| conversation.name.as_str())
        .collect();
    assert_eq!(names, ["Pavel Sorokin"]);
}

#[test]
fn a_direct_chat_is_opened_once() {
    let (mut backend, session) = signed_in();
    let first = backend.open_direct(MAIN, ME, "olga");
    assert_eq!(
        (first.kind, first.name.as_str()),
        (ConversationKind::Direct, "Olga Belova")
    );
    let second = backend.open_direct(MAIN, ME, "olga");
    assert_eq!(first.id, second.id);
    let directs = backend
        .conversations(&session.workspace_id, ME)
        .into_iter()
        .filter(|c| c.kind == ConversationKind::Direct)
        .count();
    assert_eq!(directs, 5);
}

#[test]
fn everything_pavel_wrote_has_been_read() {
    let (backend, _session) = standing_still();
    for conversation in backend.conversations(MAIN, ME) {
        for message in backend
            .history(&conversation.id)
            .into_iter()
            .filter(|message| message.author_id == ME)
        {
            assert_eq!(message.read_by, message.recipients, "{}", message.id);
            assert_eq!(message.delivery(ME), Some(Delivery::Read), "{}", message.id);
        }
    }
}

#[test]
fn everybody_but_pavel_read_all_they_were_sent() {
    let (backend, _session) = standing_still();
    for user in [
        LENA, TIMUR, "marina", "denis", "olga", "ilya", "sasha", "katya",
    ] {
        for conversation in backend.conversations(MAIN, user) {
            for message in backend.history(&conversation.id) {
                // Whether Pavel read is the next test's business.
                assert_eq!(
                    but_me(&message.read_by),
                    but_me(&message.recipients),
                    "{}",
                    message.id
                );
            }
        }
    }
}

#[test]
fn only_pavel_left_something_unread() {
    let (backend, _session) = standing_still();
    for user in [
        LENA, TIMUR, "marina", "denis", "olga", "ilya", "sasha", "katya",
    ] {
        let unread: u32 = backend
            .conversations(MAIN, user)
            .into_iter()
            .map(|conversation| conversation.unread + conversation.mentions)
            .sum();
        assert_eq!(unread, 0, "{user}");
    }

    let mut left: Vec<(String, u32, u32)> = backend
        .conversations(MAIN, ME)
        .into_iter()
        .filter(|conversation| conversation.unread > 0)
        .map(|conversation| {
            (
                conversation.name,
                conversation.unread,
                conversation.mentions,
            )
        })
        .collect();
    left.sort();
    assert_eq!(
        left,
        [
            ("Lena Mironova".into(), 1, 0),
            ("announce".into(), 2, 0),
            ("random".into(), 3, 1)
        ]
    );
}

#[test]
fn a_message_is_sending_until_the_server_takes_it() {
    let (mut backend, _chat, sent) = asked_lena();
    assert_eq!(sent.delivery(ME), Some(Delivery::Sending));

    backend.advance(DELIVERY - 1);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Sending));

    backend.advance(1);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Sent));
    assert!(read_by(&backend, &sent.id).is_empty());
}

#[test]
fn a_direct_message_is_read_once_the_partner_read_it() {
    let (mut backend, _chat, sent) = asked_lena();

    backend.advance(DELIVERY + READING - 1);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Sent));

    backend.advance(1);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Read));
    assert_eq!(read_by(&backend, &sent.id), [LENA]);
}

#[test]
fn a_channel_message_waits_for_the_last_member_to_read_it() {
    let (mut backend, session) = standing_still();
    let eng = chat_id(&backend, &session, "eng");
    // Timur is at the keyboard: nobody reads in his place.
    backend.set_typing(TIMUR, &eng, None, true);
    let sent = backend.send(&eng, None, ME, "Green on Linux too.".into());

    backend.advance(DELIVERY + READING);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Sent));
    assert_eq!(read_by(&backend, &sent.id), ["ilya"]);

    backend.mark_read(TIMUR, &eng);
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Read));
    assert_eq!(read_by(&backend, &sent.id), ["ilya", TIMUR]);
}

#[test]
fn only_the_author_sees_how_far_a_message_got() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let sent = backend.send(&general, None, LENA, "Standup in five.".into());
    assert_eq!(sent.delivery(LENA), Some(Delivery::Sending));
    assert_eq!(sent.delivery(ME), None);
}

#[test]
fn a_message_nobody_else_is_for_is_read_once_delivered() {
    let (mut backend, _session) = standing_still();
    let myself = backend.open_direct(MAIN, ME, ME);
    let sent = backend.send(&myself.id, None, ME, "Note to self.".into());
    assert_eq!(sent.delivery(ME), Some(Delivery::Sending));

    backend.advance(DELIVERY);
    backend.sync();
    assert_eq!(status_of(&backend, &sent.id), Some(Delivery::Read));
}

#[test]
fn my_message_leaves_my_counter_alone_and_raises_hers() {
    let (mut backend, chat, _sent) = asked_lena();
    assert_eq!(unread_for(&backend, &chat, ME), (0, 0));
    assert_eq!(unread_for(&backend, &chat, LENA), (1, 0));

    backend.advance(DELIVERY + READING);
    backend.sync();
    assert_eq!(unread_for(&backend, &chat, LENA), (0, 0));
}

#[test]
fn a_new_message_is_unread_for_everyone_else_and_counts_mentions() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");

    backend.send(&general, None, LENA, "Thanks @pavel and @timur!".into());

    assert_eq!(unread_for(&backend, &general, ME), (1, 1));
    assert_eq!(unread_for(&backend, &general, TIMUR), (1, 1));
    assert_eq!(unread_for(&backend, &general, "olga"), (1, 0));
    assert_eq!(unread_for(&backend, &general, LENA), (0, 0));
}

#[test]
fn an_address_and_the_start_of_a_name_mention_nobody() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    backend.send(&general, None, ME, "mail@lena, and @tim: ping".into());

    assert_eq!(unread_for(&backend, &general, LENA), (1, 0));
    assert_eq!(unread_for(&backend, &general, TIMUR), (1, 0));
}

#[test]
fn opening_a_chat_clears_what_was_unread() {
    let (mut backend, session) = signed_in();
    let random = chat_id(&backend, &session, "random");
    backend.mark_read(ME, &random);

    assert_eq!(unread_for(&backend, &random, ME), (0, 0));
    // The other chats keep their counters.
    let announce = chat_id(&backend, &session, "announce");
    assert_eq!(unread_for(&backend, &announce, ME), (2, 0));
}

#[test]
fn the_counter_counts_only_what_came_after_i_last_read() {
    let (mut backend, session) = standing_still();
    let random = chat_id(&backend, &session, "random");
    backend.mark_read(ME, &random);

    for text in ["One", "Two", "Three"] {
        backend.send(&random, None, "olga", text.into());
    }
    assert_eq!(unread_for(&backend, &random, ME), (3, 0));

    backend.mark_read(ME, &random);
    assert_eq!(unread_for(&backend, &random, ME), (0, 0));

    backend.send(&random, None, "olga", "Four".into());
    assert_eq!(unread_for(&backend, &random, ME), (1, 0));
}

#[test]
fn ten_unread_messages_are_counted_as_ten() {
    let (mut backend, session) = standing_still();
    let chat = chat_id(&backend, &session, "Lena Mironova");
    // The chat comes with one message already waiting.
    for number in 1..=9 {
        backend.send(&chat, None, LENA, format!("Message {number}"));
    }
    assert_eq!(unread_for(&backend, &chat, ME), (10, 0));

    backend.send(&chat, None, LENA, "@pavel and once more".into());
    assert_eq!(unread_for(&backend, &chat, ME), (11, 1));

    backend.mark_read(ME, &chat);
    assert_eq!(unread_for(&backend, &chat, ME), (0, 0));
}

#[test]
fn a_reply_in_a_channel_thread_badges_the_thread_not_the_channel() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let shifts = root_with(&backend, &general, "✅");
    assert_eq!(backend.unread_replies(LENA, &shifts.id), 0);

    let reply = backend.send(&general, Some(&shifts.id), ME, "Squad filter works!".into());

    assert_eq!(backend.unread_replies(LENA, &shifts.id), 1);
    assert_eq!(backend.unread_replies(TIMUR, &shifts.id), 1);
    assert_eq!(unread_for(&backend, &general, LENA), (0, 0));

    backend.mark_thread_read(LENA, &shifts.id);
    assert_eq!(backend.unread_replies(LENA, &shifts.id), 0);

    backend.advance(DELIVERY);
    backend.sync();
    // Lena read, Timur did not get to it yet.
    assert_eq!(status_of(&backend, &reply.id), Some(Delivery::Sent));
    assert_eq!(read_by(&backend, &reply.id), [LENA]);

    backend.advance(READING);
    backend.sync();
    assert_eq!(status_of(&backend, &reply.id), Some(Delivery::Read));
    assert_eq!(read_by(&backend, &reply.id), [LENA, TIMUR]);
}

#[test]
fn only_who_takes_part_in_a_thread_gets_its_badge() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let shifts = root_with(&backend, &general, "✅");

    backend.send(&general, Some(&shifts.id), ME, "Squad filter works!".into());

    // Olga is in the channel, but not in this thread.
    assert_eq!(backend.unread_replies("olga", &shifts.id), 0);
    // My own reply is not news to me.
    assert_eq!(backend.unread_replies(ME, &shifts.id), 0);
}

#[test]
fn reading_the_channel_leaves_the_thread_badged() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let shifts = root_with(&backend, &general, "✅");
    backend.send(&general, Some(&shifts.id), ME, "Squad filter works!".into());

    backend.mark_read(LENA, &general);

    assert_eq!(unread_for(&backend, &general, LENA), (0, 0));
    assert_eq!(backend.unread_replies(LENA, &shifts.id), 1);
}

#[test]
fn a_reply_that_mentions_me_stays_a_mention_until_i_read_the_thread() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let client = root_with(&backend, &general, "🎉");
    backend.send(
        &general,
        Some(&client.id),
        "marina",
        "Great, thanks @pavel!".into(),
    );

    assert_eq!(unread_for(&backend, &general, ME), (0, 1));
    assert_eq!(backend.unread_replies(ME, &client.id), 1);

    backend.mark_read(ME, &general);
    assert_eq!(unread_for(&backend, &general, ME), (0, 1));
    assert_eq!(backend.unread_replies(ME, &client.id), 1);

    backend.mark_thread_read(ME, &client.id);
    assert_eq!(unread_for(&backend, &general, ME), (0, 0));
    assert_eq!(backend.unread_replies(ME, &client.id), 0);
}

#[test]
fn a_thread_in_a_direct_chat_stays_out_of_the_chat_counter() {
    let (mut backend, session) = standing_still();
    let chat = chat_id(&backend, &session, "Lena Mironova");
    let coffee = backend
        .history(&chat)
        .into_iter()
        .find(|message| message.text.starts_with("Coffee"))
        .expect("seeded root");

    let reply = backend.send(&chat, Some(&coffee.id), ME, "Sure, 15:00 works.".into());

    assert_eq!(unread_for(&backend, &chat, LENA), (0, 0));
    assert_eq!(backend.unread_replies(LENA, &coffee.id), 1);

    backend.advance(DELIVERY + READING);
    backend.sync();
    assert_eq!(backend.unread_replies(LENA, &coffee.id), 0);
    assert_eq!(status_of(&backend, &reply.id), Some(Delivery::Read));
}

#[test]
fn the_partner_of_a_direct_chat_types_and_then_answers() {
    let (mut backend, chat, _sent) = asked_lena();
    let before = backend.history(&chat).len();

    backend.advance(TYPING - 1);
    backend.sync();
    assert!(typing_in(&backend, &chat, None).is_empty());

    backend.advance(1);
    backend.sync();
    assert_eq!(typing_in(&backend, &chat, None), [LENA]);

    backend.advance(ANSWER - TYPING - 1);
    backend.sync();
    assert_eq!(typing_in(&backend, &chat, None), [LENA]);
    assert_eq!(backend.history(&chat).len(), before);

    backend.advance(1);
    backend.sync();
    assert!(typing_in(&backend, &chat, None).is_empty());
    let history = backend.history(&chat);
    assert_eq!(
        history.last().map(|message| message.text.as_str()),
        Some("On it!")
    );
    // It waits for Pavel, who reads for himself.
    assert_eq!(unread_for(&backend, &chat, ME), (1, 0));
}

#[test]
fn in_a_channel_only_who_is_addressed_answers_in_the_thread() {
    let (mut backend, session) = standing_still();
    let eng = chat_id(&backend, &session, "eng");
    let lines = backend
        .history(&eng)
        .iter()
        .filter(|message| message.thread_root_id.is_none())
        .count();
    let sent = backend.send(&eng, None, ME, "@timur could you review this?".into());

    backend.advance(TYPING);
    backend.sync();
    assert!(typing_in(&backend, &eng, None).is_empty());
    assert_eq!(typing_in(&backend, &eng, Some(&sent.id)), [TIMUR]);

    backend.advance(ANSWER - TYPING);
    backend.sync();
    assert!(typing_in(&backend, &eng, Some(&sent.id)).is_empty());
    let replies = backend.thread(&sent.id);
    assert_eq!(authors(&replies), [TIMUR]);
    // A reply is not a new line in the channel.
    assert_eq!(
        backend
            .history(&eng)
            .iter()
            .filter(|message| message.thread_root_id.is_none())
            .count(),
        lines + 1
    );
    // The answer waits in the thread until Pavel reads it.
    assert_eq!(backend.unread_replies(ME, &sent.id), 1);
    assert_eq!(unread_for(&backend, &eng, ME), (0, 0));
    backend.mark_thread_read(ME, &sent.id);
    assert_eq!(backend.unread_replies(ME, &sent.id), 0);

    let both = backend.send(&eng, None, ME, "@timur and @ilya, your take?".into());
    backend.advance(ANSWER);
    backend.sync();
    let replies = backend.thread(&both.id);
    let mut answered = authors(&replies);
    answered.sort_unstable();
    assert_eq!(answered, ["ilya", TIMUR]);
}

#[test]
fn an_answer_in_a_direct_thread_is_badged_until_i_read_the_thread() {
    let (mut backend, session) = standing_still();
    let chat = chat_id(&backend, &session, "Lena Mironova");
    let coffee = backend
        .history(&chat)
        .into_iter()
        .find(|message| message.text.starts_with("Coffee"))
        .expect("seeded root");
    // Pavel answers from the thread, so he has read both.
    backend.mark_read(ME, &chat);
    backend.mark_thread_read(ME, &coffee.id);
    let mine = backend.send(&chat, Some(&coffee.id), ME, "Sure, 15:00 works.".into());

    backend.advance(TYPING);
    backend.sync();
    assert_eq!(typing_in(&backend, &chat, Some(&coffee.id)), [LENA]);
    assert!(typing_in(&backend, &chat, None).is_empty());

    backend.advance(ANSWER - TYPING);
    backend.sync();
    assert!(typing_in(&backend, &chat, Some(&coffee.id)).is_empty());
    assert_eq!(authors(&backend.thread(&coffee.id)), [ME, LENA]);
    assert_eq!(backend.unread_replies(ME, &coffee.id), 1);
    assert_eq!(unread_for(&backend, &chat, ME), (0, 0));

    backend.mark_thread_read(ME, &coffee.id);
    assert_eq!(backend.unread_replies(ME, &coffee.id), 0);
    assert_eq!(status_of(&backend, &mine.id), Some(Delivery::Read));
}

#[test]
fn nobody_is_played_who_is_at_the_keyboard() {
    let (mut backend, session) = standing_still();
    let eng = chat_id(&backend, &session, "eng");
    backend.send(&eng, None, TIMUR, "Looking at it now.".into());
    let sent = backend.send(&eng, None, ME, "@timur and @ilya, review?".into());

    backend.advance(ANSWER);
    backend.sync();

    assert!(typing_in(&backend, &eng, None).is_empty());
    assert_eq!(authors(&backend.thread(&sent.id)), ["ilya"]);
    assert_eq!(read_by(&backend, &sent.id), ["ilya"]);
}

#[test]
fn my_own_typing_is_not_shown_to_me_and_passes() {
    let (mut backend, chat, _sent) = asked_lena();

    backend.set_typing(ME, &chat, None, true);
    assert!(typing_in(&backend, &chat, None).is_empty());
    assert_eq!(
        backend
            .typing(LENA, &chat, None)
            .into_iter()
            .map(|member| member.id)
            .collect::<Vec<_>>(),
        [ME]
    );

    backend.advance(TYPING_WINDOW - 1);
    assert_eq!(backend.typing(LENA, &chat, None).len(), 1);

    backend.advance(1);
    assert!(backend.typing(LENA, &chat, None).is_empty());
}

#[test]
fn typing_in_a_thread_is_not_typing_in_the_channel() {
    let (mut backend, session) = standing_still();
    let general = chat_id(&backend, &session, "general");
    let shifts = root_with(&backend, &general, "✅");

    backend.set_typing(LENA, &general, Some(&shifts.id), true);
    assert!(typing_in(&backend, &general, None).is_empty());
    assert_eq!(typing_in(&backend, &general, Some(&shifts.id)), [LENA]);

    backend.set_typing(LENA, &general, Some(&shifts.id), false);
    assert!(typing_in(&backend, &general, Some(&shifts.id)).is_empty());
}

#[test]
fn one_sync_catches_up_on_everything_that_fell_due() {
    let (mut backend, chat, first) = asked_lena();
    let second = backend.send(&chat, None, ME, "And the design review?".into());

    backend.advance(3_600_000);
    backend.sync();

    assert_eq!(status_of(&backend, &first.id), Some(Delivery::Read));
    assert_eq!(status_of(&backend, &second.id), Some(Delivery::Read));
    assert!(typing_in(&backend, &chat, None).is_empty());
    let history = backend.history(&chat);
    let answers: Vec<&str> = history
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(|message| message.text.as_str())
        .collect();
    assert_eq!(answers, ["On it!", "Got it, thanks! 👍"]);
    assert_eq!(unread_for(&backend, &chat, ME), (2, 0));
}
