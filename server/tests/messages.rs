use spider_proto::spider::v1::{Message, Reaction, event_envelope::Event};
use spider_server::error::Error;
use spider_server::mock::{World, world::now};
// Each test binary takes a part of the support; the rest is another's.
#[allow(dead_code)]
mod support;
use support::world::{LENA, MAIN, MARINA, ME, TIMUR, me, post, root_of, signed_in, told};

#[test]
fn a_reply_joins_the_thread_of_its_root() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let reply = post(&mut world, "general", &root.id, "On it.");
    assert_eq!(reply.thread_root_id, root.id);
    assert!(reply.server_sequence_id > root.server_sequence_id);

    let after = root_of(&world, "general", "Moving the client");
    assert_eq!(after.reply_count, root.reply_count + 1);
    // Who replied, in the order of their first reply: Marina is already in
    // the thread, and the author of the root joins once they reply too.
    assert_eq!(after.reply_author_ids, ["marina", "pavel"]);
    assert_eq!(after.thread_last_reply_at_ms, reply.created_ms);

    // The reply waits in its thread: the chat itself is without it.
    let page = world
        .list_messages(ME, "general", 0, 100)
        .expect("a member");
    assert!(page.messages.iter().all(|message| message.id != reply.id));
}
#[test]
fn only_the_author_edits_or_deletes() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let marina = signed_in(MARINA, MAIN);
    assert_eq!(
        world.edit_message(&marina, &root.id, "Mine now.".to_owned(), None),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.delete_message(&marina, &root.id, None),
        Err(Error::Forbidden)
    );
}
#[test]
fn an_edited_message_is_told_to_everybody() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Standup at five.");
    let edited = world
        .edit_message(&me(), &mine.id, "Standup at **5:15**.".to_owned(), None)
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
    world
        .delete_message(&me(), &mine.id, None)
        .expect("the author");
    let page = world
        .list_messages(LENA, "general", 0, 100)
        .expect("a member");
    let last = page.messages.last().expect("the message is still there");
    assert_eq!(last.id, mine.id);
    assert_eq!(last.server_sequence_id, mine.server_sequence_id);
    assert!(last.deleted);
    assert!(last.text.is_empty());

    assert!(told(&world, LENA).into_iter().any(
        |event| matches!(event, Event::MessageDeleted(deleted) if deleted.id == mine.id && deleted.server_sequence_id == mine.server_sequence_id)
    ));
}
#[test]
fn a_reaction_is_set_not_toggled() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Release is out.");
    let react = |world: &mut World, active| {
        world
            .set_reaction(LENA, &mine.id, "🔥", active, None)
            .expect("a member")
    };
    react(&mut world, true);
    react(&mut world, true);
    let reactions = |world: &World| {
        world
            .presented_message(&mine.id, ME)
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
        world.set_reaction(LENA, &private.id, "🔥", true, None),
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
            .message
    };
    let first = send(&mut world);
    let again = send(&mut world);
    assert_eq!(first.id, again.id);
    assert_eq!(world.messages.len(), before + 1);
}
#[test]
fn pages_of_history_go_oldest_first_and_say_whether_more_wait() {
    let world = World::seeded(now());
    let newest = world.list_messages(ME, "general", 0, 2).expect("a member");
    assert!(newest.has_older);
    assert_eq!(newest.messages.len(), 2);
    assert!(newest.messages[0].server_sequence_id < newest.messages[1].server_sequence_id);
    let older = world
        .list_messages(ME, "general", newest.messages[0].server_sequence_id, 100)
        .expect("a member");
    assert!(!older.has_older);
    assert!(
        older
            .messages
            .last()
            .expect("the page before")
            .server_sequence_id
            < newest.messages[0].server_sequence_id
    );
    // Only the chat itself: replies wait in their threads.
    assert!(
        older
            .messages
            .iter()
            .all(|message| message.thread_root_id.is_empty())
    );
    // No page is larger than the caller asked for.
    let whole = world.list_messages(ME, "general", 0, 3).expect("a member");
    assert_eq!(whole.messages.len(), 3);
}
#[test]
fn replies_are_listed_under_their_root() {
    let world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let page = world.list_replies(ME, &root.id, 0, 30).expect("a member");
    assert_eq!(page.root.id, root.id);
    assert!(!page.has_older);
    assert_eq!(page.replies.len(), 2);
    assert!(
        page.replies
            .iter()
            .all(|reply| reply.thread_root_id == root.id)
    );
    assert_eq!(
        world.list_replies(ME, &page.replies[0].id, 0, 30),
        Err(Error::InvalidArgument("a reply starts no thread"))
    );
}
#[test]
fn a_message_with_nothing_in_it_is_not_sent_nor_edited_nor_is_an_emoji() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    assert_eq!(
        world
            .send(&me(), "general", "", "", "   ".to_owned())
            .map(|_| ()),
        Err(Error::InvalidArgument("the text is empty"))
    );
    assert_eq!(
        world
            .edit_message(&me(), &root.id, String::new(), None)
            .map(|_| ()),
        Err(Error::InvalidArgument("the text is empty"))
    );
    assert_eq!(
        world.set_reaction(ME, &root.id, "", true, None),
        Err(Error::InvalidArgument("the emoji is empty"))
    );
}
#[test]
fn a_reply_hangs_only_on_a_message_of_its_chat_that_starts_a_thread() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let other = root_of(&world, "eng", "Deploying the schedule migration");
    let reply = |world: &mut World, on: &str| {
        world
            .send(&me(), "general", on, "", "Hi".to_owned())
            .map(|_| ())
    };
    assert_eq!(
        reply(&mut world, &other.id),
        Err(Error::InvalidArgument("not a message of this conversation"))
    );
    let replies = world
        .list_replies(ME, &root.id, 0, 30)
        .expect("a member")
        .replies;
    assert_eq!(
        reply(&mut world, &replies[0].id),
        Err(Error::InvalidArgument("not a message of this conversation"))
    );
    assert_eq!(
        reply(&mut world, "nowhere"),
        Err(Error::NotFound("message"))
    );
}
#[test]
fn a_thread_says_when_its_last_reply_was_and_who_replied() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "general", "Moving the client");
    let before = world.list_replies(ME, &root.id, 0, 30).expect("a member");
    assert!(!before.replies.is_empty());
    post(&mut world, "general", &root.id, "Mine too");
    let after = world.list_replies(ME, &root.id, 0, 30).expect("a member");
    assert_eq!(after.replies.len(), before.replies.len() + 1);
    assert_eq!(after.root.reply_count, before.root.reply_count + 1);
    assert!(after.root.thread_last_reply_at_ms > before.root.thread_last_reply_at_ms);
    // Whoever replied already is listed once, however often they reply.
    let mine = |root: &Message| {
        root.reply_author_ids
            .iter()
            .filter(|id| id.as_str() == ME)
            .count()
    };
    assert_eq!(mine(&after.root), mine(&before.root).max(1));
}
#[test]
fn a_reaction_gathers_whoever_leaves_it_and_goes_with_the_last_of_them() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Look here");
    let who = |world: &World| {
        world
            .messages
            .iter()
            .find(|message| message.id == mine.id)
            .expect("the message")
            .reactions
            .iter()
            .find(|reaction| reaction.emoji == "🔥")
            .map(|reaction| reaction.user_ids.clone())
    };
    world
        .set_reaction(LENA, &mine.id, "🔥", true, None)
        .expect("Lena reacts");
    // Setting what is set already changes nothing; another joins the same one.
    world
        .set_reaction(LENA, &mine.id, "🔥", true, None)
        .expect("again");
    world
        .set_reaction(TIMUR, &mine.id, "🔥", true, None)
        .expect("Timur too");
    assert_eq!(who(&world), Some(vec!["lena".into(), "timur".into()]));
    // Taking off who is not on changes nothing; one leaves, the other stays.
    world
        .set_reaction(MARINA, &mine.id, "🔥", false, None)
        .expect("nothing to take off");
    world
        .set_reaction(LENA, &mine.id, "🔥", false, None)
        .expect("Lena takes hers off");
    assert_eq!(who(&world), Some(vec!["timur".into()]));
    // With the last of them the reaction goes.
    world
        .set_reaction(TIMUR, &mine.id, "🔥", false, None)
        .expect("Timur takes his off");
    assert_eq!(who(&world), None);
}
#[test]
fn a_page_asked_for_with_no_size_is_of_the_usual_size() {
    let world = World::seeded(now());
    let usual = world
        .list_messages(ME, "general", 0, 0)
        .expect("a member")
        .messages;
    let all = world
        .list_messages(ME, "general", 0, 100)
        .expect("a member")
        .messages;
    assert_eq!(usual.len(), 30.min(all.len()));
    assert_eq!(usual[..], all[all.len() - usual.len()..]);
}
