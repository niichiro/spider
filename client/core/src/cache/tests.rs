use rusqlite::Connection;
use rusqlite_migration::{M, Migrations};

use crate::cache::Account;
use crate::core::PAGE;
use crate::model::{Conversation, ConversationKind, Member, Message, Presence, Reaction, moment};

use super::{Cache, Store, account, conversation, member, message, receipt, schema};

const ME: &str = "pavel";
const OTHERS: [&str; 2] = ["lena", "timur"];

fn store() -> Store {
    Store::memory(ME, "artek-2026").expect("a cache of its own")
}

fn person(id: &str) -> Member {
    Member {
        id: id.into(),
        name: id.into(),
        full_name: format!("{} Full", capitalize(id)),
        title: "Engineer".into(),
        email: format!("{id}@artek.example"),
        presence: Presence::Active,
        color: 0x11_22_33,
        utc_offset: 3,
    }
}

fn capitalize(text: &str) -> String {
    let mut capitalized = String::with_capacity(text.len());
    for (index, sign) in text.chars().enumerate() {
        capitalized.push(if index == 0 {
            sign.to_ascii_uppercase()
        } else {
            sign
        });
    }
    capitalized
}

fn channel(id: &str) -> Conversation {
    Conversation {
        id: id.into(),
        kind: ConversationKind::Channel,
        name: format!("#{id}"),
        topic: String::new(),
        partner_id: None,
        member_ids: [ME].into_iter().chain(OTHERS).map(String::from).collect(),
        is_private: false,
        last_server_sequence_id: 0,
        last_message_at: None,
        favorite: false,
        muted: false,
        last_read_server_sequence_id: 0,
        unread: 0,
        mentions: 0,
    }
}

fn said(id: &str, chat: &str, number: u64, author: &str) -> Message {
    Message {
        id: id.into(),
        conversation_id: chat.into(),
        thread_root_id: None,
        author_id: author.into(),
        server_sequence_id: Some(number),
        created_at: moment(1000 * number as i64),
        text: format!("Message {id}"),
        edited: false,
        deleted: false,
        reactions: Vec::new(),
        reply_count: 0,
        reply_authors: Vec::new(),
        last_reply_at: None,
        unread_replies: 0,
        recipients: Vec::new(),
        read_by: Vec::new(),
        failed: false,
    }
}

fn reply(id: &str, chat: &str, root: &str, number: u64, author: &str) -> Message {
    let mut message = said(id, chat, number, author);
    message.thread_root_id = Some(root.into());
    message
}

/// Written `at` milliseconds in.
fn unsent(id: &str, chat: &str, at: u64) -> Message {
    let mut message = said(id, chat, 0, ME);
    message.server_sequence_id = None;
    message.created_at = moment(at as i64);
    message
}

fn ids(messages: &[Message]) -> Vec<&str> {
    messages.iter().map(|message| message.id.as_str()).collect()
}

fn loaded(store: &mut Store, chat: &str) {
    store
        .write(|db| {
            for other in OTHERS {
                member::put(db, &person(other))?;
            }
            conversation::put(db, &channel(chat))?;
            conversation::mark_chat_loaded(db, chat, false)
        })
        .expect("a chat is put");
}

#[test]
fn the_account_of_a_cache_is_written_once_and_keeps_its_place() {
    let mut store = store();
    store
        .write(|db| {
            account::ensure(db, "lena", "artek-lounge")?;
            account::set_server_sequence_id(db, 41)?;
            account::set_open_conversation(db, Some("general"))?;
            account::set_workspace_name(db, "Artek")
        })
        .expect("the account is noted");
    assert_eq!(
        store.read(account::get).expect("the account"),
        Account {
            user_id: ME.into(),
            workspace_id: "artek-2026".into(),
            workspace_name: "Artek".into(),
            server_sequence_id: 41,
            open_conversation_id: Some("general".into()),
        }
    );
}

#[test]
fn members_stay_in_the_order_the_server_lists_them() {
    let mut store = store();
    store
        .write(|db| {
            member::put(db, &person("timur"))?;
            member::put(db, &person("lena"))?;
            let mut timur = person("timur");
            timur.presence = Presence::Away;
            member::put(db, &timur)
        })
        .expect("members are put");
    let members = store.read(member::all).expect("the members");
    assert_eq!(
        members
            .iter()
            .map(|member| member.id.as_str())
            .collect::<Vec<_>>(),
        ["timur", "lena"]
    );
    assert_eq!(members[0].presence, Presence::Away);
}

#[test]
fn whoever_left_the_workspace_is_gone_from_the_cache() {
    let mut store = store();
    store
        .write(|db| member::replace(db, &[person("pavel"), person("lena"), person("timur")]))
        .expect("members are put");
    store
        .write(|db| member::replace(db, &[person("pavel"), person("marina")]))
        .expect("members are replaced");
    let members = store.read(member::all).expect("the members");
    assert_eq!(
        members
            .iter()
            .map(|member| member.id.as_str())
            .collect::<Vec<_>>(),
        ["pavel", "marina"]
    );
}

#[test]
fn what_a_chat_keeps_of_its_messages_survives_what_the_server_tells_of_it_again() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            conversation::mark_chat_loaded(db, "general", true)?;
            let mut told_again = channel("general");
            told_again.favorite = true;
            told_again.last_server_sequence_id = 12;
            conversation::put(db, &told_again)
        })
        .expect("the chat is told of again");
    assert!(
        store
            .read(|db| conversation::is_loaded(db, "general"))
            .expect("loaded")
    );
    assert!(
        store
            .read(|db| conversation::has_older(db, "general"))
            .expect("older")
    );
    let told_again = store
        .read(|db| conversation::get(db, "general"))
        .expect("the chat")
        .expect("still there");
    assert!(told_again.favorite);
    assert_eq!(told_again.last_server_sequence_id, 12);
    assert_eq!(told_again.member_ids, ["pavel", "lena", "timur"]);
}

#[test]
fn a_chat_that_is_no_longer_listed_is_gone_with_what_it_held() {
    let mut store = store();
    loaded(&mut store, "general");
    loaded(&mut store, "random");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::put(db, &said("m2", "random", 1, "lena"))?;
            message::put(db, &unsent("p1", "random", 5))
        })
        .expect("messages are put");
    store
        .write(|db| conversation::replace(db, &[channel("general")]))
        .expect("the chats are replaced");
    assert_eq!(store.read(conversation::all).expect("the chats").len(), 1);
    assert_eq!(
        ids(&store
            .read(|db| message::chat(db, "general"))
            .expect("the log")
            .0),
        ["m1"]
    );
    assert_eq!(store.read(|db| message::get(db, "m2")).expect("read"), None);
    assert_eq!(store.read(|db| message::get(db, "p1")).expect("read"), None);
}

#[test]
fn the_members_of_a_chat_come_in_the_order_of_the_server() {
    let mut store = store();
    store
        .write(|db| {
            member::replace(db, &["pavel", "lena", "timur", "marina"].map(person))?;
            // The server lists Timur before Lena in this chat.
            let mut listed = channel("eng");
            listed.member_ids = vec!["pavel".into(), "timur".into(), "marina".into()];
            conversation::put(db, &listed)
        })
        .expect("a chat with its members");
    let listed = store
        .read(|db| conversation::get(db, "eng"))
        .expect("read")
        .expect("the chat");
    assert_eq!(listed.member_ids, ["pavel", "timur", "marina"]);
    let directory = store.read(member::all).expect("the members");
    let names: Vec<&str> = listed
        .member_ids
        .iter()
        .filter_map(|id| directory.iter().find(|member| &member.id == id))
        .map(|member| member.name.as_str())
        .collect();
    assert_eq!(names, ["pavel", "timur", "marina"]);
}

#[test]
fn the_chat_is_oldest_first_with_what_is_on_its_way_at_the_end() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            for (id, number) in [("m3", 3), ("m1", 1), ("m2", 2)] {
                message::put(db, &said(id, "general", number, "lena"))?;
            }
            message::put(db, &unsent("later", "general", 20))?;
            message::put(db, &unsent("sooner", "general", 10))
        })
        .expect("messages are put");
    let (chat, has_older) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(ids(&chat), ["m1", "m2", "m3", "sooner", "later"]);
    assert!(!has_older);
    assert_eq!(chat[0].text, "Message m1");
    assert_eq!(chat[3].server_sequence_id, None);
    assert_eq!(chat[3].delivery(ME), Some(crate::model::Delivery::Sending));
}

#[test]
fn the_queue_hands_out_the_oldest_first_and_skips_what_was_refused() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &unsent("first", "general", 10))?;
            message::put(db, &unsent("second", "general", 20))?;
            message::put(db, &unsent("third", "general", 30))?;
            message::set_failed(db, "first", true)
        })
        .expect("messages are put");
    fn next(store: &Store) -> Option<String> {
        store
            .read(message::next_pending)
            .expect("the next one")
            .map(|message| message.id)
    }
    assert_eq!(next(&store).as_deref(), Some("second"));
    let mut taken = said("m9", "general", 9, ME);
    taken.recipients = OTHERS.iter().map(|other| (*other).to_owned()).collect();
    store
        .write(|db| message::accept_message(db, &taken, "second"))
        .expect("the second is taken");
    assert_eq!(next(&store).as_deref(), Some("third"));
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(ids(&chat), ["m9", "first", "third"]);
    assert_eq!(chat[1].delivery(ME), Some(crate::model::Delivery::Failed));
    assert_eq!(chat[0].delivery(ME), Some(crate::model::Delivery::Sent));
}

#[test]
fn what_the_server_made_of_a_message_takes_the_place_of_what_waited_for_it() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| message::put(db, &unsent("key-1", "general", 10)))
        .expect("a message on its way");
    let taken = said("m1", "general", 1, ME);
    assert_eq!(
        store
            .write(|db| message::accept_message(db, &taken, "key-1"))
            .expect("taken"),
        Some("key-1".into())
    );
    // Brought again by the stream, nothing waits for it any more.
    assert_eq!(
        store
            .write(|db| message::accept_message(db, &taken, "key-1"))
            .expect("taken again"),
        None
    );
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(ids(&chat), ["m1"]);
}

#[test]
fn a_refused_message_can_be_sent_again_or_taken_back() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &unsent("later", "general", 10))?;
            message::put(db, &unsent("gone", "general", 20))?;
            message::put(db, &said("kept", "general", 1, "lena"))
        })
        .expect("messages are put");
    let mut changes = Vec::new();
    store
        .write(|db| {
            changes.push(message::set_failed(db, "later", true)?);
            changes.push(message::set_failed(db, "later", false)?);
            // What the server took cannot be refused, nor taken back.
            changes.push(message::set_failed(db, "kept", true)?);
            changes.push(message::discard_pending(db, "kept")?);
            changes.push(message::discard_pending(db, "gone")?);
            changes.push(message::discard_pending(db, "gone")?);
            changes.push(message::discard_pending(db, "nobody")?);
            Ok(())
        })
        .expect("the changes are made");
    assert_eq!(changes, [true, true, false, false, true, false, false]);
}

#[test]
fn a_deleted_message_keeps_its_place_without_its_text_and_its_reactions() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::react(db, "m1", "🔥", ME, true)
        })
        .expect("a message with a reaction")
        .expect("the message as it stands");
    let deleted = store
        .write(|db| message::set_deleted(db, "m1"))
        .expect("deleted")
        .expect("still there");
    assert!(deleted.deleted);
    assert_eq!(deleted.text, "");
    assert!(deleted.reactions.is_empty());
    assert_eq!(deleted.server_sequence_id, Some(1));
    assert!(
        store
            .write(|db| message::set_deleted(db, "m9"))
            .expect("deleted")
            .is_none()
    );
}

#[test]
fn reactions_are_kept_in_the_order_they_came_in() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| message::put(db, &said("m1", "general", 1, "lena")))
        .expect("a message");
    let reactions = store
        .write(|db| {
            for (emoji, member) in [("🔥", "lena"), ("✅", "timur"), ("🔥", "timur")] {
                assert!(message::react(db, "m1", emoji, member, true)?.is_some());
            }
            Ok(message::react(db, "m1", "🔥", "lena", false)?.map(|row| row.reactions))
        })
        .expect("reactions are set")
        .expect("the message as it stands");
    assert_eq!(
        reactions,
        [
            Reaction::new("🔥", &["timur"]),
            Reaction::new("✅", &["timur"]),
        ]
    );
    assert!(
        store
            .write(|db| message::react(db, "m9", "🔥", ME, true))
            .expect("set")
            .is_none()
    );
}

#[test]
fn trimming_leaves_the_last_page_and_tells_that_more_waits() {
    let mut store = store();
    loaded(&mut store, "general");
    loaded(&mut store, "random");
    loaded(&mut store, "eng");
    store
        .write(|db| {
            let pages = PAGE as u64;
            for number in 1..=pages + 5 {
                message::put(db, &said(&format!("g{number}"), "general", number, "lena"))?;
            }
            // A thread with more replies than a page, and a reply whose root
            // is among the messages of `eng` that trimming takes away.
            for number in 1..=pages + 3 {
                message::put(db, &said(&format!("e{number}"), "eng", number, "lena"))?;
            }
            message::put(db, &said("root", "random", 1, "lena"))?;
            for number in 1..=pages + 3 {
                message::put(
                    db,
                    &reply(&format!("r{number}"), "random", "root", number + 1, "lena"),
                )?;
            }
            message::put(db, &reply("orphan", "eng", "e1", 200, "lena"))?;
            message::put(db, &unsent("mine", "general", 10))
        })
        .expect("more than a page");
    // Trimming is what opening the cache does: a cache that was trimmed is
    // opened again, and has to stand being trimmed twice.
    store.write(|db| message::trim(db)).expect("trimmed");
    store.write(|db| message::trim(db)).expect("trimmed again");

    let (chat, has_older) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(chat.len(), PAGE + 1, "the last page and what is on its way");
    assert_eq!(chat[0].id, "g6");
    assert_eq!(chat.last().map(|message| message.id.as_str()), Some("mine"));
    assert!(has_older);

    let (chat, has_older) = store
        .read(|db| message::chat(db, "random"))
        .expect("the log");
    assert_eq!(ids(&chat), ["root"]);
    assert!(!has_older);
    let Some((replies, has_older)) = store
        .read(|db| message::replies(db, "root"))
        .expect("the thread")
    else {
        panic!("the root of the thread is still there")
    };
    assert_eq!(replies.len(), PAGE);
    assert_eq!(replies[0].id, "r4");
    assert!(has_older);

    assert_eq!(
        store.read(|db| message::get(db, "e1")).expect("read"),
        None,
        "the tail of `eng` starts after it"
    );
    assert_eq!(
        store.read(|db| message::get(db, "orphan")).expect("read"),
        None,
        "a thread without its root in the cache cannot be opened"
    );
}

#[test]
fn the_edges_of_what_is_cached_tell_where_a_page_starts_and_ends() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::put(db, &said("m2", "general", 4, "lena"))?;
            message::put(db, &reply("r1", "general", "m1", 2, "lena"))?;
            message::put(db, &reply("r2", "general", "m1", 7, "lena"))
        })
        .expect("messages are put");
    let edge =
        |what: fn(&rusqlite::Connection, &str, Option<&str>) -> rusqlite::Result<Option<u64>>,
         thread| {
            store
                .read(|db| what(db, "general", thread))
                .expect("the edge")
        };
    assert_eq!(edge(message::oldest_server_sequence_id, None), Some(1));
    assert_eq!(edge(message::newest_server_sequence_id, None), Some(4));
    assert_eq!(
        edge(message::oldest_server_sequence_id, Some("m1")),
        Some(2)
    );
    assert_eq!(
        edge(message::newest_server_sequence_id, Some("m1")),
        Some(7)
    );
    assert_eq!(
        edge(message::newest_server_sequence_id, Some("nowhere")),
        None
    );
}

#[test]
fn a_thread_is_only_asked_for_by_a_root_that_is_cached() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::put(db, &reply("r1", "general", "m1", 2, "timur"))?;
            message::put(db, &reply("r2", "general", "m1", 3, "lena"))?;
            message::put(db, &reply("mine", "general", "m1", 0, ME))
        })
        .expect("a thread");
    let mut mine = unsent("mine", "general", 10);
    mine.thread_root_id = Some("m1".into());
    store
        .write(|db| message::put(db, &mine))
        .expect("a reply on its way");
    let Some((replies, has_older)) = store
        .read(|db| message::replies(db, "m1"))
        .expect("the thread")
    else {
        panic!("the root is in the cache")
    };
    assert_eq!(ids(&replies), ["r1", "r2", "mine"]);
    assert!(!has_older);
    assert_eq!(
        store.read(|db| message::replies(db, "m9")).expect("asked"),
        None
    );
}

#[test]
fn a_conversation_the_cache_does_not_know_holds_no_chat_yet() {
    let store = store();
    assert!(
        !store
            .read(|db| conversation::is_loaded(db, "nowhere"))
            .expect("asked")
    );
    let (chat, has_older) = store
        .read(|db| message::chat(db, "nowhere"))
        .expect("an empty log");
    assert!(chat.is_empty());
    assert!(!has_older);
}

#[test]
fn clearing_a_chat_keeps_what_came_after_the_page() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::put(db, &said("m2", "general", 2, "lena"))
        })
        .expect("messages are put");
    // The page covers up to the first one: the second came later, and stays.
    store
        .write(|db| message::clear_chat(db, "general", 1))
        .expect("cleared");
    let ids: Vec<String> = store
        .read(|db| message::chat(db, "general"))
        .expect("the log")
        .0
        .iter()
        .map(|row| row.id.clone())
        .collect();
    assert_eq!(ids, ["m2"]);
}

#[test]
fn clearing_a_chat_keeps_what_is_on_its_way() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            message::put(db, &said("m1", "general", 1, "lena"))?;
            message::put(db, &reply("r1", "general", "m1", 2, "lena"))?;
            message::put(db, &unsent("mine", "general", 10))
        })
        .expect("messages are put");
    store
        .write(|db| message::clear_chat(db, "general", u64::MAX))
        .expect("cleared");
    assert_eq!(
        store
            .read(|db| message::chat(db, "general"))
            .expect("the log")
            .0
            .len(),
        1
    );
    // The replies of the thread are not the chat's to clear.
    assert_eq!(
        store
            .read(|db| message::get(db, "r1"))
            .expect("read")
            .map(|message| message.id),
        Some("r1".into())
    );
    store
        .write(|db| message::drop_accepted(db))
        .expect("forgotten");
    let (chat, _) = store
        .read(|db| message::chat(db, "general"))
        .expect("the log");
    assert_eq!(ids(&chat), ["mine"]);
}

#[test]
fn a_mark_moves_forward_and_never_back() {
    let mut store = store();
    loaded(&mut store, "general");
    store
        .write(|db| {
            receipt::put_mark(db, "general", "", "lena", 5)?;
            receipt::put_mark(db, "general", "", "lena", 3)
        })
        .expect("marks are put");
    let reads = store
        .read(|db| receipt::marks_of_chat(db, "general"))
        .expect("the marks");
    assert_eq!(reads[""]["lena"], 5);
}

#[test]
fn a_mark_of_a_chat_the_cache_does_not_keep_is_not_kept() {
    let mut store = store();
    // Said of by a server that lists more than it told of: no word of an
    // error, and nothing kept of it.
    store
        .write(|db| receipt::put_mark(db, "nowhere", "", "lena", 5))
        .expect("the cache goes on");
    let reads = store
        .read(|db| receipt::marks_of_chat(db, "nowhere"))
        .expect("asked");
    assert!(reads.is_empty());
}

#[test]
fn how_far_my_message_got_is_read_off_the_marks_of_those_it_is_for() {
    let mut store = store();
    loaded(&mut store, "general");
    let mut mine = said("mine", "general", 5, ME);
    mine.recipients = OTHERS.iter().map(|other| (*other).to_owned()).collect();
    store
        .write(|db| {
            message::put(db, &mine)?;
            receipt::put_mark(db, "general", "", "lena", 4)
        })
        .expect("a message of mine");
    fn read_by(store: &Store) -> Vec<String> {
        store
            .read(|db| message::get(db, "mine"))
            .expect("read")
            .expect("the message")
            .read_by
    }
    assert_eq!(
        read_by(&store),
        Vec::<String>::new(),
        "four is short of five"
    );
    store
        .write(|db| receipt::put_mark(db, "general", "", "lena", 5))
        .expect("Lena reads on");
    assert_eq!(read_by(&store), ["lena"]);
    store
        .write(|db| receipt::put_mark(db, "general", "", "timur", 9))
        .expect("Timur reads past it");
    assert_eq!(read_by(&store), ["lena", "timur"]);
}

#[test]
fn a_reply_is_read_by_the_marks_of_its_thread_not_of_its_chat() {
    let mut store = store();
    loaded(&mut store, "general");
    let mut mine = reply("mine", "general", "m1", 6, ME);
    mine.recipients = vec!["lena".into()];
    store
        .write(|db| {
            message::put(db, &mine)?;
            receipt::put_mark(db, "general", "", "lena", 20)
        })
        .expect("a reply of mine");
    fn read_by(store: &Store) -> Vec<String> {
        store
            .read(|db| message::get(db, "mine"))
            .expect("read")
            .expect("the reply")
            .read_by
    }
    assert_eq!(read_by(&store), Vec::<String>::new());
    store
        .write(|db| receipt::put_mark(db, "general", "m1", "lena", 6))
        .expect("Lena reads the thread");
    assert_eq!(read_by(&store), ["lena"]);
}

fn plan(store: &Store, statement: &str) -> Vec<String> {
    store
        .read(|conn| {
            let mut stmt = conn.prepare(&format!("EXPLAIN QUERY PLAN {statement}"))?;
            let steps = stmt
                .query_map([], |row| row.get::<_, String>(3))?
                .collect::<Result<_, _>>()?;
            Ok(steps)
        })
        .expect("the statement is explained")
}

fn the_chat_plan(store: &Store) -> Vec<String> {
    let statement = message::ACCEPTED.replace(
        "{where_is}",
        "conversation_id = 'general' AND thread_root_id IS NULL",
    );
    plan(store, &message::sql(&statement))
}

#[test]
fn the_chat_of_a_conversation_comes_down_the_index_of_its_tail() {
    let steps = the_chat_plan(&store());
    assert!(
        steps
            .iter()
            .any(|step| step.contains("USING INDEX message_tail")),
        "{steps:?}"
    );
    assert!(
        !steps.iter().any(|step| step.contains("TEMP B-TREE")),
        "the index is in the order of the log: {steps:?}"
    );
}

#[test]
fn the_replies_of_a_thread_come_down_the_index_of_the_thread() {
    let statement = message::ACCEPTED.replace("{where_is}", "thread_root_id = 'm1'");
    let steps = plan(&store(), &message::sql(&statement));
    assert!(
        steps
            .iter()
            .any(|step| step.contains("USING INDEX message_replies")),
        "{steps:?}"
    );
    assert!(
        !steps.iter().any(|step| step.contains("TEMP B-TREE")),
        "{steps:?}"
    );
}

#[test]
fn the_queue_comes_down_the_index_of_what_is_on_its_way() {
    let steps = plan(&store(), &message::sql(message::NEXT_PENDING));
    assert!(
        steps
            .iter()
            .any(|step| step.contains("USING INDEX message_pending")),
        "{steps:?}"
    );
    assert!(
        !steps.iter().any(|step| step.contains("TEMP B-TREE")),
        "the index is in the order of the queue: {steps:?}"
    );
}

/// What a cache held when the server counted the messages of each chat apart,
/// and the events of each member apart.
const AS_IT_WAS: &str = "
    INSERT INTO account (id, user_id, workspace_id, workspace_name, stream_seq, open_conversation_id)
        VALUES (1, 'pavel', 'artek-2026', 'Artek', 41, 'general');
    INSERT INTO conversation (id, kind, name, topic, is_private, last_seq, last_read_seq,
                              unread, mentions, tail_loaded)
        VALUES ('general', 0, '#general', '', 0, 12, 9, 3, 1, 1);
    INSERT INTO message (id, conversation_id, seq, thread_root_id, author_id, created_ms, text)
        VALUES ('taken', 'general', 12, NULL, 'lena', 1000, 'Taken under the old numbers');
    INSERT INTO message (id, conversation_id, seq, thread_root_id, author_id, created_ms, text,
                         recipients)
        VALUES ('waiting', 'general', NULL, NULL, 'pavel', 2000, 'Still to be sent', '[\"lena\"]');
    INSERT INTO message (id, conversation_id, seq, thread_root_id, author_id, created_ms, text,
                         recipients, failed)
        VALUES ('refused', 'general', NULL, NULL, 'pavel', 3000, 'The server would not take it',
                '[\"lena\"]', 1);
    INSERT INTO read_receipt (conversation_id, thread_root_id, member_id, up_to_seq)
        VALUES ('general', '', 'lena', 9);
";

#[test]
fn a_cache_of_other_numbers_is_asked_for_anew_and_keeps_what_is_to_be_sent() {
    let folder = tempfile::tempdir().expect("a folder of its own");
    let path = folder.path().join("spider.sqlite");
    {
        let mut conn = Connection::open(&path).expect("the cache of the time opens");
        Migrations::new(vec![M::up(schema::V1)])
            .to_latest(&mut conn)
            .expect("the cache as it was made then");
        conn.execute_batch(AS_IT_WAS).expect("what it held");
    }

    let store = Store::open(&path, ME, "artek-2026").expect("the cache is brought up to date");

    let account = store.account().expect("the account");
    assert_eq!(
        account.server_sequence_id, 0,
        "the server is asked from a snapshot"
    );
    assert_eq!(account.open_conversation_id.as_deref(), Some("general"));
    assert!(store.message("taken").expect("looked for").is_none());
    let (messages, has_older) = store.chat("general").expect("the chat");
    assert!(!has_older);
    assert_eq!(ids(&messages), ["waiting", "refused"]);
    assert!(
        messages
            .iter()
            .all(|message| message.server_sequence_id.is_none() && message.read_by.is_empty())
    );
    assert!(!messages[0].failed);
    assert!(messages[1].failed);
    assert_eq!(
        store
            .next_pending()
            .expect("the next one")
            .map(|message| message.id),
        Some("waiting".into())
    );
    let chat = store
        .conversation("general")
        .expect("looked for")
        .expect("the chat is still listed");
    assert_eq!(
        (
            chat.last_server_sequence_id,
            chat.last_read_server_sequence_id,
            chat.unread,
            chat.mentions
        ),
        (0, 0, 0, 0)
    );
    assert!(!store.chat_loaded("general").expect("looked for"));
}
