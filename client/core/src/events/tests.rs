use spider_proto::spider::v1::{
    CaughtUpEvent, Conversation, ConversationRemovedEvent, ConversationState,
    ConversationUpdatedEvent, EventEnvelope, Member, MemberUpdatedEvent, Message,
    MessageDeletedEvent, MessageNewEvent, MessageUpdatedEvent, Presence, PresenceChangedEvent,
    ReadReceiptEvent, ReadyEvent, ResyncRequiredEvent, Workspace, event_envelope::Event,
};

use super::{Flow, Told, Touched, apply};
use crate::cache::Cache;
use crate::cache::{Store, account, conversation, member, message, receipt};
use crate::model::{Message as Kept, Preference, Presence as KeptPresence};
use crate::view::{Shown, View};
use crate::wire;
use jiff::Timestamp;

const ME: &str = "pavel";
const LENA: &str = "lena";

fn envelope(number: u64, event: Event) -> EventEnvelope {
    EventEnvelope {
        server_sequence_id: number,
        event: Some(event),
    }
}

fn said(id: &str, chat: &str, number: u64, author: &str) -> Message {
    Message {
        id: id.into(),
        conversation_id: chat.into(),
        author_id: author.into(),
        server_sequence_id: number,
        created_ms: 1_000,
        text: format!("Message {id}"),
        ..Default::default()
    }
}

fn reply(id: &str, chat: &str, root: &str, number: u64, author: &str) -> Message {
    Message {
        thread_root_id: root.into(),
        ..said(id, chat, number, author)
    }
}

fn came(message: Message) -> Event {
    Event::MessageNew(MessageNewEvent {
        message: Some(message),
    })
}

fn told(message: Message) -> Event {
    Event::MessageUpdated(MessageUpdatedEvent {
        message: Some(message),
    })
}

fn gone(id: &str) -> Event {
    Event::MessageDeleted(MessageDeletedEvent {
        id: id.into(),
        ..Default::default()
    })
}

fn person(id: &str) -> Member {
    Member {
        id: id.into(),
        name: id.into(),
        full_name: id.into(),
        presence: Presence::Active.into(),
        ..Default::default()
    }
}

fn chat(id: &str) -> Conversation {
    Conversation {
        id: id.into(),
        kind: 1,
        name: id.into(),
        member_ids: vec![ME.into(), LENA.into()],
        state: Some(ConversationState::default()),
        ..Default::default()
    }
}

/// `general` and `random` in the cache, the chat of `general` loaded, the UI on `general`.
fn opened(store: &mut Store) -> View {
    store
        .write(|db| {
            member::put(db, &wire::member(&person(ME)))?;
            member::put(db, &wire::member(&person(LENA)))?;
            conversation::put(db, &wire::conversation(&chat("general")))?;
            conversation::put(db, &wire::conversation(&chat("random")))?;
            conversation::mark_chat_loaded(db, "general", false)?;
            message::put(db, &wire::message(&said("m1", "general", 1, LENA)))?;
            message::put(db, &wire::message(&said("root", "general", 2, LENA)))
        })
        .expect("the cache is filled");
    let mut view = View::default();
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: None,
    });
    view
}

/// Applies the events in one transaction, as the engine does.
fn applied(
    store: &mut Store,
    view: &View,
    events: Vec<EventEnvelope>,
) -> (Vec<Told>, Touched, Flow) {
    let mut changes = Vec::new();
    let mut touched = Touched::default();
    let mut flow = Flow::GoOn;
    store
        .in_transaction(|cache| {
            for event in &events {
                flow = apply(view, ME, cache, event, &mut changes, &mut touched)?;
            }
            Ok(())
        })
        .expect("the batch is applied");
    (changes, touched, flow)
}

fn ids(list: &[String]) -> Vec<&str> {
    list.iter().map(String::as_str).collect()
}

fn rows(list: &[Kept]) -> Vec<&str> {
    list.iter().map(|row| row.id.as_str()).collect()
}

fn new_message_places(touched: &Touched) -> Vec<(String, Option<String>)> {
    touched
        .new_messages
        .iter()
        .map(|place| (place.conversation_id.clone(), place.thread_root_id.clone()))
        .collect()
}

fn kept(store: &Store, id: &str) -> Kept {
    store
        .read(|db| message::get(db, id))
        .expect("read")
        .expect("kept")
}

#[test]
fn a_message_is_kept_only_where_the_ui_can_show_it() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);

    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, came(said("m9", "random", 1, LENA)))],
    );
    assert!(touched.chat.is_empty());
    assert_eq!(store.read(|db| message::get(db, "m9")).expect("read"), None);

    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(2, came(said("m2", "general", 3, LENA)))],
    );
    assert_eq!(rows(&touched.chat), ["m2"]);
    assert_eq!(new_message_places(&touched), [("general".into(), None)]);
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(chat.len(), 3);
}

#[test]
fn a_message_older_than_what_the_chat_or_the_thread_keeps_is_not_kept() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let mut view = opened(&mut store);
    // The chat keeps a page that starts at `m2`.
    store
        .write(|db| {
            message::clear_chat(db, "general", u64::MAX)?;
            message::put(db, &wire::message(&said("m2", "general", 2, LENA)))
        })
        .expect("a page of the log");

    // What came before it belongs to the page before it.
    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, came(said("m1", "general", 1, LENA)))],
    );
    assert!(touched.chat.is_empty());
    assert!(touched.new_messages.is_empty());
    assert_eq!(store.read(|db| message::get(db, "m1")).expect("read"), None);
    assert_eq!(
        store
            .read(|db| message::oldest_server_sequence_id(db, "general", None))
            .expect("the oldest"),
        Some(2),
        "so the page before it still starts where it did"
    );

    store
        .write(|db| {
            message::put(db, &wire::message(&said("root", "general", 5, LENA)))?;
            message::set_replies_loaded(db, "root")?;
            message::put(db, &wire::message(&reply("r3", "general", "root", 7, LENA)))
        })
        .expect("a thread with a page of replies");
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(2, came(reply("r2", "general", "root", 6, LENA)))],
    );
    assert!(touched.thread.is_empty());
    assert_eq!(store.read(|db| message::get(db, "r2")).expect("read"), None);

    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(3, came(reply("r4", "general", "root", 8, LENA)))],
    );
    assert_eq!(rows(&touched.thread), ["r4"]);
}

#[test]
fn my_own_message_is_nothing_new_to_read() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, came(said("mine", "general", 3, ME)))],
    );
    assert_eq!(rows(&touched.chat), ["mine"]);
    assert!(touched.new_messages.is_empty());
}

#[test]
fn a_reply_is_kept_once_its_thread_was_opened() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let mut view = opened(&mut store);
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let first = reply("r1", "general", "root", 3, LENA);

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(1, came(first.clone()))]);
    assert!(touched.thread.is_empty());
    assert_eq!(store.read(|db| message::get(db, "r1")).expect("read"), None);

    store
        .write(|db| message::set_replies_loaded(db, "root"))
        .expect("the thread is opened");
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(2, came(first))]);
    assert_eq!(rows(&touched.thread), ["r1"]);
    assert!(touched.chat.is_empty(), "a reply waits in its thread");
    assert_eq!(
        new_message_places(&touched),
        [("general".into(), Some("root".into()))]
    );
}

#[test]
fn a_reply_to_a_thread_the_cache_does_not_hold_is_not_kept() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    // The thread is of a conversation whose messages are not there, and of a
    // root older than the page.
    for (at, root, number) in [("random", "old", 3), ("general", "older", 4)] {
        let (changes, touched, flow) = applied(
            &mut store,
            &view,
            vec![envelope(number, came(reply("r1", at, root, number, LENA)))],
        );
        assert!(changes.is_empty() && touched.chat.is_empty() && touched.thread.is_empty());
        assert_eq!(flow, Flow::GoOn);
        assert_eq!(store.read(|db| message::get(db, "r1")).expect("read"), None);
    }
}

#[test]
fn what_the_server_made_of_my_message_takes_the_place_of_what_waited() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let on_its_way = Kept::pending("key-1", "general", None, ME, Timestamp::now(), "Hi".into());
    store
        .write(|db| message::put(db, &on_its_way))
        .expect("a message on its way");
    let mut taken = said("m3", "general", 3, ME);
    taken.client_message_id = "key-1".into();

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(1, came(taken.clone()))]);
    assert_eq!(rows(&touched.chat), ["m3"]);
    assert_eq!(ids(&touched.chat_gone), ["key-1"]);
    assert!(touched.new_messages.is_empty(), "it is the member's own");
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(chat[2].id, "m3");
    assert_eq!(chat.len(), 3);

    // Brought again by the stream, nothing waits for it any more.
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(2, came(taken))]);
    assert!(touched.chat_gone.is_empty());
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(chat.len(), 3);
}

#[test]
fn an_update_or_a_deletion_changes_only_what_the_cache_holds() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);

    let mut outside = said("m9", "random", 1, LENA);
    outside.text = "Edited".into();
    let (changes, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, told(outside)), envelope(2, gone("m9"))],
    );
    assert!(changes.is_empty() && touched.chat.is_empty());
    assert_eq!(store.read(|db| message::get(db, "m9")).expect("read"), None);

    let mut edited = said("m1", "general", 1, LENA);
    edited.text = "Edited".into();
    edited.edited_ms = 2_000;
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(3, told(edited))]);
    assert_eq!(rows(&touched.chat), ["m1"]);
    let row = kept(&store, "m1");
    assert_eq!((row.text.as_str(), row.edited), ("Edited", true));

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(4, gone("m1"))]);
    assert_eq!(rows(&touched.chat), ["m1"]);
    let row = kept(&store, "m1");
    assert!(row.deleted);
    assert_eq!(row.server_sequence_id, Some(1));
}

#[test]
fn a_reaction_is_set_and_told_where_the_message_shows() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let mut view = opened(&mut store);
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let set = |id: &str| {
        Event::ReactionSet(spider_proto::spider::v1::ReactionSetEvent {
            message_id: id.into(),
            conversation_id: "general".into(),
            emoji: "🔥".into(),
            member_id: LENA.into(),
            active: true,
        })
    };

    // The root is shown in the chat and, beside it, in the thread.
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(1, set("root"))]);
    assert_eq!(rows(&touched.chat), ["root"]);
    assert_eq!(rows(&touched.thread), ["root"]);
    let reactions = kept(&store, "root").reactions;
    assert_eq!(reactions.len(), 1);
    assert_eq!(reactions[0].user_ids, [LENA]);

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(2, set("m9"))]);
    assert!(touched.chat.is_empty() && touched.thread.is_empty());
}

#[test]
fn a_mark_moves_my_messages_of_its_place_only() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let mut view = opened(&mut store);
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let mut mine = said("mine", "general", 3, ME);
    mine.recipient_ids = vec![LENA.into()];
    let mut mine_reply = reply("mine-reply", "general", "root", 4, ME);
    mine_reply.recipient_ids = vec![LENA.into()];
    store
        .write(|db| {
            message::put(db, &wire::message(&mine))?;
            message::put(db, &wire::message(&mine_reply))?;
            message::set_replies_loaded(db, "root")
        })
        .expect("my messages");
    let mark = |thread: &str, up_to_server_sequence_id: u64| {
        Event::ReadReceipt(ReadReceiptEvent {
            conversation_id: "general".into(),
            thread_root_id: thread.into(),
            member_id: LENA.into(),
            up_to_server_sequence_id,
        })
    };

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(1, mark("", 3))]);
    assert_eq!(rows(&touched.chat), ["mine"]);
    assert!(
        touched.thread.is_empty(),
        "the chat's mark is not the thread's"
    );
    assert_eq!(touched.chat[0].read_by, [LENA], "told of as it stands");

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(2, mark("elsewhere", 9))]);
    assert!(touched.chat.is_empty() && touched.thread.is_empty());

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(3, mark("root", 4))]);
    assert_eq!(rows(&touched.thread), ["mine-reply"]);
    assert_eq!(touched.thread[0].read_by, [LENA]);
    assert!(
        touched.chat.is_empty(),
        "the thread's mark is not the chat's"
    );
}

#[test]
fn what_came_twice_in_one_batch_is_told_of_once_as_it_stands_last() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let mut mine = said("mine", "general", 3, ME);
    mine.recipient_ids = vec![LENA.into()];
    store
        .write(|db| message::put(db, &wire::message(&mine)))
        .expect("a message of mine");
    let mut edited = mine.clone();
    edited.text = "Edited".into();
    edited.edited_ms = 2_000;
    let mark = ReadReceiptEvent {
        conversation_id: "general".into(),
        member_id: LENA.into(),
        up_to_server_sequence_id: 3,
        ..Default::default()
    };

    let (_, touched, _) = applied(
        &mut store,
        &view,
        vec![
            envelope(1, told(edited)),
            envelope(2, Event::ReadReceipt(mark)),
        ],
    );
    let [row] = &touched.chat[..] else {
        panic!("told of once: {:?}", rows(&touched.chat));
    };
    assert_eq!((row.text.as_str(), row.edited), ("Edited", true));
    assert_eq!(row.read_by, [LENA]);
}

#[test]
fn a_snapshot_replaces_everybody_the_chats_and_the_marks() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    store
        .write(|db| receipt::put_mark(db, "general", "", "timur", 1))
        .expect("a mark that the snapshot does not know");
    let mut with_unread = chat("general");
    with_unread.state = Some(ConversationState {
        unread_count: 2,
        ..Default::default()
    });
    let ready = Event::Ready(ReadyEvent {
        me: Some(person(ME)),
        workspaces: vec![Workspace {
            id: "artek-2026".into(),
            name: "Artek".into(),
            member_count: 2,
        }],
        members: vec![person(LENA)],
        conversations: vec![with_unread],
        receipts: vec![ReadReceiptEvent {
            conversation_id: "general".into(),
            member_id: LENA.into(),
            up_to_server_sequence_id: 5,
            ..Default::default()
        }],
    });

    let (changes, touched, _) = applied(&mut store, &view, vec![envelope(1, ready)]);
    assert!(touched.in_step, "a snapshot is where the client is in step");
    let [Told::MemberList(members), Told::ConversationList(chats)] = &changes[..] else {
        panic!("everybody and the chats are told of: {changes:?}");
    };
    assert_eq!(members.len(), 2);
    assert_eq!(chats.len(), 1);
    assert_eq!(chats[0].unread, 2);

    let (workspace, reads, loaded) = store
        .read(|db| {
            Ok((
                account::get(db)?.workspace_name,
                receipt::marks_of_chat(db, "general")?,
                conversation::is_loaded(db, "general")?,
            ))
        })
        .expect("read");
    assert_eq!(workspace, "Artek");
    assert_eq!(reads[""]["lena"], 5);
    assert_eq!(reads[""].len(), 1, "the marks are what the snapshot gives");
    assert!(
        loaded,
        "what the cache holds of the log is not the snapshot's to say"
    );
}

#[test]
fn being_told_to_start_over_and_being_caught_up_are_told_apart() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let (_, touched, flow) = applied(
        &mut store,
        &view,
        vec![envelope(1, Event::ResyncRequired(ResyncRequiredEvent {}))],
    );
    assert_eq!(flow, Flow::StartOver);
    assert!(!touched.in_step);

    let (_, touched, flow) = applied(
        &mut store,
        &view,
        vec![envelope(1, Event::CaughtUp(CaughtUpEvent {}))],
    );
    assert_eq!(flow, Flow::GoOn);
    assert!(
        touched.in_step,
        "the end of a replay is where the client is in step"
    );
}

#[test]
fn a_chat_told_of_again_is_replaced_and_a_chat_gone_is_taken_away() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let mut starred = chat("general");
    starred.state = Some(ConversationState {
        favorite: true,
        ..Default::default()
    });
    let (changes, _, _) = applied(
        &mut store,
        &view,
        vec![envelope(
            1,
            Event::ConversationUpdated(ConversationUpdatedEvent {
                conversation: Some(starred),
            }),
        )],
    );
    let [Told::ConversationUpdated(one)] = &changes[..] else {
        panic!("the chat is told of: {changes:?}");
    };
    assert!(one.preference(Preference::Favorite));
    assert!(
        store
            .read(|db| conversation::is_loaded(db, "general"))
            .expect("read")
    );

    let (changes, _, _) = applied(
        &mut store,
        &view,
        vec![envelope(
            2,
            Event::ConversationRemoved(ConversationRemovedEvent {
                conversation_id: "random".into(),
            }),
        )],
    );
    assert!(matches!(&changes[..], [Told::ConversationRemoved(id)] if id == "random"));
    assert_eq!(
        store
            .read(|db| conversation::get(db, "random"))
            .expect("read"),
        None
    );
}

#[test]
fn a_member_whose_presence_changed_is_told_of_by_who_they_are_and_kept_as_they_are_now() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let away = Event::PresenceChanged(PresenceChangedEvent {
        member_id: LENA.into(),
        presence: Presence::Away.into(),
    });
    let (changes, _, _) = applied(&mut store, &view, vec![envelope(1, away)]);
    // Who Lena is, the core knows already: the event only says where she is now.
    assert_eq!(
        changes,
        [Told::PresenceChanged {
            member_id: LENA.into(),
            presence: KeptPresence::Away
        }]
    );
    let kept = store.read(|db| member::get(db, LENA)).expect("read");
    assert_eq!(kept.map(|kept| kept.presence), Some(KeptPresence::Away));
}

#[test]
fn an_echo_of_a_message_of_the_members_for_a_chat_the_cache_let_go_keeps_nothing() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    // A message of the member's on its way in a chat that is then left.
    let on_its_way = Kept::pending("key-1", "random", None, ME, Timestamp::now(), "Hi".into());
    store
        .write(|db| message::put(db, &on_its_way))
        .expect("written");
    applied(
        &mut store,
        &view,
        vec![envelope(
            1,
            Event::ConversationRemoved(ConversationRemovedEvent {
                conversation_id: "random".into(),
            }),
        )],
    );

    // The server's echo of it comes all the same: the chat is not brought
    // back by it, and nothing breaks.
    let echo = Message {
        id: "m-echo".into(),
        conversation_id: "random".into(),
        client_message_id: "key-1".into(),
        author_id: ME.into(),
        server_sequence_id: 1,
        created_ms: 5,
        ..Default::default()
    };
    let (changes, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(
            2,
            Event::MessageNew(MessageNewEvent {
                message: Some(echo),
            }),
        )],
    );
    assert!(changes.is_empty(), "{changes:?}");
    assert!(touched.chat_gone.is_empty());
    assert_eq!(
        store
            .read(|db| conversation::get(db, "random"))
            .expect("read"),
        None
    );
    assert_eq!(
        store.read(|db| message::get(db, "m-echo")).expect("read"),
        None
    );
}
#[test]
fn a_member_told_of_again_is_told_of_as_they_are_now() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let mut new_chief = person(LENA);
    new_chief.title = "Chief of everything".into();
    let told_of = |member: Option<Member>| Event::MemberUpdated(MemberUpdatedEvent { member });

    let (changes, _, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, told_of(Some(new_chief)))],
    );
    let [Told::MemberUpdated(member)] = &changes[..] else {
        panic!("the member is told of: {changes:?}")
    };
    assert_eq!(member.title, "Chief of everything");
    let kept = store.read(|db| member::get(db, LENA)).expect("read");
    assert_eq!(
        kept.map(|kept| kept.title),
        Some("Chief of everything".into())
    );

    let (changes, _, _) = applied(&mut store, &view, vec![envelope(2, told_of(None))]);
    assert!(changes.is_empty(), "{changes:?}");
}

#[test]
fn an_event_that_says_nothing_changes_nothing_and_the_stream_goes_on() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    let (changes, touched, flow) = applied(
        &mut store,
        &view,
        vec![
            envelope(1, Event::MessageNew(MessageNewEvent { message: None })),
            envelope(
                2,
                Event::MessageUpdated(MessageUpdatedEvent { message: None }),
            ),
            EventEnvelope {
                server_sequence_id: 3,
                event: None,
            },
        ],
    );
    assert!(changes.is_empty(), "{changes:?}");
    assert!(touched.chat.is_empty() && touched.thread.is_empty());
    assert!(touched.new_messages.is_empty());
    assert_eq!(flow, Flow::GoOn, "nobody is told to start over");
}

#[test]
fn what_changed_in_the_thread_shown_beside_the_chat_is_shown_there() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let mut view = opened(&mut store);
    store
        .write(|db| message::set_replies_loaded(db, "root"))
        .expect("the thread is opened");
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let first = reply("r1", "general", "root", 3, LENA);
    applied(&mut store, &view, vec![envelope(1, came(first.clone()))]);

    let mut changed = first;
    changed.text = "Changed".into();
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(2, told(changed))]);
    assert_eq!(rows(&touched.thread), ["r1"]);
    assert!(
        touched.chat.is_empty(),
        "a reply is shown in its thread only"
    );

    // The root of the open thread is shown beside the chat as well.
    let mut root = said("root", "general", 2, LENA);
    root.text = "Root changed".into();
    let (_, touched, _) = applied(&mut store, &view, vec![envelope(3, told(root))]);
    assert_eq!(rows(&touched.chat), ["root"]);
    assert_eq!(rows(&touched.thread), ["root"]);
}

#[test]
fn what_changed_where_nobody_looks_is_shown_nowhere() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    store
        .write(|db| message::put(db, &wire::message(&said("x1", "random", 1, LENA))))
        .expect("kept, though its log is not shown");

    // A message that is not there, and one of a chat that is not open.
    let (changes, touched, _) = applied(
        &mut store,
        &view,
        vec![envelope(1, gone("nowhere")), envelope(2, gone("x1"))],
    );
    assert!(changes.is_empty(), "{changes:?}");
    assert!(touched.chat.is_empty() && touched.thread.is_empty());

    let nowhere = View::default();
    let (_, touched, _) = applied(&mut store, &nowhere, vec![envelope(3, gone("m1"))]);
    assert!(touched.chat.is_empty() && touched.thread.is_empty());
    let kept = kept(&store, "m1");
    assert!(kept.deleted);
}

#[test]
fn the_echo_of_a_reply_of_mine_takes_the_waiting_one_out_of_the_thread() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    store
        .write(|db| message::set_replies_loaded(db, "root"))
        .expect("the thread is opened");
    let mut view = opened(&mut store);
    view.moved_to(Shown {
        conversation_id: "general".into(),
        thread_root_id: Some("root".into()),
    });
    let on_its_way = Kept::pending(
        "key-2",
        "general",
        Some("root".into()),
        ME,
        Timestamp::now(),
        "Me too".into(),
    );
    store
        .write(|db| message::put(db, &on_its_way))
        .expect("a reply on its way");
    let mut taken = reply("r9", "general", "root", 3, ME);
    taken.client_message_id = "key-2".into();

    let (_, touched, _) = applied(&mut store, &view, vec![envelope(1, came(taken))]);
    assert_eq!(ids(&touched.thread_gone), ["key-2"]);
    assert!(touched.chat_gone.is_empty(), "nothing waited in the log");
    assert_eq!(rows(&touched.thread), ["r9"]);
}

#[test]
fn a_snapshot_of_another_workspace_leaves_ours_as_we_knew_it() {
    let mut store = Store::memory(ME, "artek-2026").expect("a cache");
    let view = opened(&mut store);
    store
        .write(|db| account::set_workspace_name(db, "Artek"))
        .expect("named");
    let ready = ReadyEvent {
        me: Some(person(ME)),
        workspaces: vec![Workspace {
            id: "artek-lounge".into(),
            name: "The lounge".into(),
            member_count: 4,
        }],
        ..Default::default()
    };

    applied(&mut store, &view, vec![envelope(1, Event::Ready(ready))]);
    let ours = store.read(account::get).expect("read");
    assert_eq!(ours.workspace_name, "Artek");
}
