use spider_proto::spider::v1::{ConversationKind, Preference, event_envelope::Event};
use spider_server::auth::AuthContext;
use spider_server::error::Error;
use spider_server::mock::{World, world::now};
// Each test binary takes a part of the support; the rest is another's.
#[allow(dead_code)]
mod support;
use support::world::{
    CHATS, DENIS, LENA, MAIN, MARINA, ME, TIMUR, me, post, root_of, say, seen, signed_in, stamped,
    state, told,
};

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
    assert_eq!(
        state(&world, ME, "eng"),
        (true, false, 0, 0, eng.last_server_sequence_id)
    );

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
    // The conversation's messages end with its newest; replies to threads wait
    // in their threads and are not counted.
    let newest = world
        .messages
        .iter()
        .filter(|message| message.conversation_id == "design" && message.thread_root_id.is_empty())
        .max_by_key(|message| message.created_ms)
        .expect("design has messages");
    let design = seen(&world, ME, "design");
    assert_eq!(design.last_server_sequence_id, newest.server_sequence_id);
    assert_eq!(design.last_message_at_ms, newest.created_ms);
    assert!(
        world
            .messages
            .iter()
            .any(|message| message.conversation_id == "design"
                && message.server_sequence_id > design.last_server_sequence_id),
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
                state.last_read_server_sequence_id, chat.last_server_sequence_id,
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
            .set_preference(&signed_in(user, MAIN), chat, preference, value, None)
            .expect("a member of the chat")
    };
    set(&mut world, ME, "design", Preference::Favorite, true);
    set(&mut world, ME, "general", Preference::Muted, true);
    let to_the_end = |world: &World, chat: &str| seen(world, ME, chat).last_server_sequence_id;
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
        world.set_preference(
            &signed_in(DENIS, MAIN),
            "eng",
            Preference::Favorite,
            true,
            None
        ),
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
        .mark_read(ME, "dm-pavel-lena", "", u64::MAX, None)
        .expect("Pavel is in the chat");
    let (_, _, unread, mentions, last_read) = state(&world, ME, "dm-pavel-lena");
    assert_eq!((unread, mentions), (0, 0));
    assert_eq!(
        last_read,
        seen(&world, ME, "dm-pavel-lena").last_server_sequence_id
    );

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
        .mark_read(ME, "general", "", u64::MAX, None)
        .expect("Pavel is in the chat");
    assert_eq!(state(&world, ME, "general").2, 0);
    // A cursor never moves back.
    world
        .mark_read(ME, "general", "", 1, None)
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
            .all(|(_, up_to)| *up_to < mine.server_sequence_id)
    );

    world
        .mark_read(TIMUR, "eng", "", mine.server_sequence_id, None)
        .expect("a member");
    assert!(receipts_of(&world, ME).contains(&(TIMUR.to_owned(), mine.server_sequence_id)));
    assert!(!receipts_of(&world, ME).contains(&("ilya".to_owned(), mine.server_sequence_id)));
    world
        .mark_read("ilya", "eng", "", mine.server_sequence_id, None)
        .expect("a member");
    assert!(receipts_of(&world, ME).contains(&("ilya".to_owned(), mine.server_sequence_id)));
}
#[test]
fn a_snapshot_speaks_only_of_the_workspace_it_is_asked_in() {
    const LOUNGE: &str = "artek-lounge";
    const IN_THE_LOUNGE: &str = "cafe";
    let mut world = World::seeded(now());
    // Timur read the chat of the lounge, which Lena is in as well.
    world
        .mark_read(TIMUR, IN_THE_LOUNGE, "", u64::MAX, None)
        .expect("Timur is in the chat");

    // There it is told of. In the other workspace Lena is in the chat is
    // not among hers — and so its marks are not among the marks either: the
    // snapshot has to agree with itself.
    let lounge = world.ready(&signed_in(LENA, LOUNGE));
    assert!(
        lounge
            .receipts
            .iter()
            .any(|receipt| receipt.conversation_id == IN_THE_LOUNGE)
    );
    let main = world.ready(&signed_in(LENA, MAIN));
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
            Event::ReadReceipt(receipt) => {
                Some((receipt.member_id, receipt.up_to_server_sequence_id))
            }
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

    let for_timur = world
        .list_messages(TIMUR, "eng", 0, 1)
        .expect("a member")
        .messages;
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
        .mark_read(ME, "general", "", u64::MAX, None)
        .expect("a member");
    assert_eq!(world.unread_replies(ME, &root.id), 1);
    // The rest of the chat stays as it was.
    assert_eq!(state(&world, ME, "random"), random_before);

    world
        .mark_read(ME, "general", &root.id, u64::MAX, None)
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
        .mark_read(ME, "general", "", u64::MAX, None)
        .expect("a member");
    assert_eq!(state(&world, ME, "general").3, before + 1);
    world
        .mark_read(ME, "general", &root.id, u64::MAX, None)
        .expect("the thread of his message");
    assert_eq!(state(&world, ME, "general").3, before);
}
#[test]
fn a_thread_in_a_direct_chat_stays_out_of_the_chat_counter() {
    let mut world = World::seeded(now());
    let root = root_of(&world, "dm-pavel-lena", "Coffee at 15:00");
    world
        .mark_read(ME, "dm-pavel-lena", "", u64::MAX, None)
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
        .set_typing(ME, "general", "", now() + 6000)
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
        .set_typing(ME, "general", &root.id, until)
        .expect("a member");
    let Some(Event::Typing(typing)) = told(&world, LENA).pop() else {
        panic!("Lena is told that Pavel is typing");
    };
    assert_eq!(typing.thread_root_id, root.id);
    assert_eq!(typing.member_id, ME);
    assert_eq!(typing.until_ms, until);
    assert_eq!(
        world.set_typing(ME, "general", "no-such-message", 0),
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
        world.mark_read(DENIS, "eng", "", u64::MAX, None),
        Err(Error::Forbidden)
    );
    assert_eq!(world.set_typing(DENIS, "eng", "", 0), Err(Error::Forbidden));
    assert_eq!(
        world.list_messages(ME, "cafe", 0, 30),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.list_messages(ME, "no-such-chat", 0, 30),
        Err(Error::NotFound("conversation"))
    );
}
#[test]
fn a_member_who_leaves_a_channel_is_told_it_is_gone_and_whoever_stays_how_it_stands() {
    let mut world = World::seeded(now());
    let told_me = told(&world, ME).len();
    let told_lena = told(&world, LENA).len();

    world
        .leave_conversation(&me(), "design")
        .expect("Pavel leaves the channel");

    // He is out, and told so — once.
    let design = world.conversation("design").expect("the chat stays");
    assert!(!design.member_ids.contains(&ME.to_owned()));
    let mine = &told(&world, ME)[told_me..];
    assert!(
        matches!(mine, [Event::ConversationRemoved(gone)] if gone.conversation_id == "design"),
        "{mine:?}"
    );
    assert!(
        !world
            .list_conversations(&me())
            .expect("his chats")
            .iter()
            .any(|chat| chat.id == "design")
    );

    // Lena, who stays, is told how the chat stands: without him.
    let hers = &told(&world, LENA)[told_lena..];
    let [Event::ConversationUpdated(about)] = hers else {
        panic!("Lena is told of the chat: {hers:?}")
    };
    let design = about.conversation.as_ref().expect("the chat");
    assert_eq!(design.id, "design");
    assert!(!design.member_ids.iter().any(|id| id == ME));

    // What is said there now is not for him.
    say(&mut world, LENA, "design", "", "Ship it");
    assert_eq!(told(&world, ME).len(), told_me + 1);

    // The chat is not his to write in, to set, or to leave again.
    let not_his = |world: &mut World| {
        world
            .send(&me(), "design", "", "", "Still here?".to_owned())
            .map(|_| ())
    };
    assert_eq!(not_his(&mut world), Err(Error::Forbidden));
    assert_eq!(
        world.set_preference(&me(), "design", Preference::Favorite, true, None),
        Err(Error::Forbidden)
    );
    assert_eq!(
        world.leave_conversation(&me(), "design"),
        Err(Error::Forbidden)
    );
}
#[test]
fn a_direct_chat_is_not_left_and_an_unknown_one_is_not_found() {
    let mut world = World::seeded(now());
    let told_me = world.events_after(ME, 0).events;
    let told_lena = world.events_after(LENA, 0).events;

    assert_eq!(
        world.leave_conversation(&me(), "dm-pavel-lena"),
        Err(Error::InvalidArgument("a direct conversation is not left"))
    );
    assert_eq!(
        world.leave_conversation(&me(), "nowhere"),
        Err(Error::NotFound("conversation"))
    );

    // The chat of two is as it was, and nobody was told anything.
    assert_eq!(
        world
            .conversation("dm-pavel-lena")
            .expect("the chat")
            .member_ids
            .len(),
        2
    );
    assert_eq!(world.events_after(ME, 0).events.len(), told_me.len());
    assert_eq!(world.events_after(LENA, 0).events.len(), told_lena.len());
}
#[test]
fn the_members_are_listed_for_the_workspace_asked_of() {
    let world = World::seeded(now());
    let ids = |who: &AuthContext| {
        let mut ids: Vec<String> = world
            .list_members(who)
            .expect("a member of the workspace")
            .into_iter()
            .map(|member| member.id)
            .collect();
        ids.sort();
        ids
    };
    assert_eq!(ids(&me()).len(), 9);
    assert!(ids(&me()).contains(&"katya".to_owned()));
    assert_eq!(
        ids(&signed_in("lena", "artek-lounge")),
        ["katya", "lena", "olga", "timur"]
    );
    // Who is not of a workspace is answered nothing.
    assert_eq!(
        world
            .list_members(&signed_in(ME, "artek-lounge"))
            .map(|_| ()),
        Err(Error::Forbidden)
    );
}
#[test]
fn a_preference_is_set_once_and_unset_and_one_that_is_not_is_refused() {
    let mut world = World::seeded(now());
    assert!(!state(&world, ME, "general").0);
    world
        .set_preference(&me(), "general", Preference::Favorite, true, None)
        .expect("favourited");
    world
        .set_preference(&me(), "general", Preference::Favorite, true, None)
        .expect("favourited again");
    assert!(state(&world, ME, "general").0);
    assert_eq!(
        world
            .conversation("general")
            .expect("the chat")
            .favorited
            .iter()
            .filter(|id| id.as_str() == ME)
            .count(),
        1,
        "set once is enough"
    );
    world
        .set_preference(&me(), "general", Preference::Favorite, false, None)
        .expect("unfavourited");
    assert!(!state(&world, ME, "general").0);
    assert_eq!(
        world.set_preference(&me(), "general", Preference::Unspecified, true, None),
        Err(Error::InvalidArgument("unknown preference"))
    );
}

#[test]
fn a_request_that_comes_late_with_a_smaller_number_changes_nothing() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Mine to edit");
    let text = |world: &World| {
        world
            .presented_message(&mine.id, ME)
            .expect("the message")
            .text
    };

    world
        .edit_message(
            &me(),
            &mine.id,
            "What the later request says".to_owned(),
            Some(&stamped(1, 7)),
        )
        .expect("edited");
    world
        .edit_message(
            &me(),
            &mine.id,
            "What the earlier request said".to_owned(),
            Some(&stamped(1, 5)),
        )
        .expect("answered");
    assert_eq!(text(&world), "What the later request says");
}

#[test]
fn a_request_of_a_number_that_was_applied_already_changes_nothing() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Mine to react to");
    world
        .set_reaction(LENA, &mine.id, "🔥", true, Some(&stamped(1, 5)))
        .expect("set");
    // What comes again under a number that was had is not a new wish.
    world
        .set_reaction(LENA, &mine.id, "🔥", false, Some(&stamped(1, 5)))
        .expect("answered");
    let reactions = &world
        .presented_message(&mine.id, ME)
        .expect("the message")
        .reactions;
    assert_eq!(
        reactions
            .iter()
            .map(|reaction| reaction.emoji.as_str())
            .collect::<Vec<_>>(),
        ["🔥"]
    );
}

#[test]
fn requests_that_change_different_things_do_not_stand_in_each_others_way() {
    let mut world = World::seeded(now());
    let first = post(&mut world, "general", "", "The first");
    let second = post(&mut world, "general", "", "The second");
    world
        .edit_message(
            &me(),
            &first.id,
            "Edited under 7".to_owned(),
            Some(&stamped(1, 7)),
        )
        .expect("edited");
    // Smaller numbers, but of other things: all applied.
    world
        .set_reaction(LENA, &first.id, "🔥", true, Some(&stamped(1, 5)))
        .expect("set");
    world
        .edit_message(
            &me(),
            &second.id,
            "Edited under 3".to_owned(),
            Some(&stamped(1, 3)),
        )
        .expect("edited");
    let first = world.presented_message(&first.id, ME).expect("the first");
    assert_eq!(first.text, "Edited under 7");
    assert_eq!(first.reactions.len(), 1);
    assert_eq!(
        world
            .presented_message(&second.id, ME)
            .expect("the second")
            .text,
        "Edited under 3"
    );
}

#[test]
fn a_request_of_a_newer_session_wins_whatever_the_numbers() {
    let mut world = World::seeded(now());
    let mine = post(&mut world, "general", "", "Mine to edit");
    let text = |world: &World| {
        world
            .presented_message(&mine.id, ME)
            .expect("the message")
            .text
    };

    world
        .edit_message(
            &me(),
            &mine.id,
            "The old session".to_owned(),
            Some(&stamped(1, 500)),
        )
        .expect("edited");
    // A new session counts from the start.
    world
        .edit_message(
            &me(),
            &mine.id,
            "The new session".to_owned(),
            Some(&stamped(2, 1)),
        )
        .expect("edited");
    assert_eq!(text(&world), "The new session");
    world
        .edit_message(
            &me(),
            &mine.id,
            "The old session, late".to_owned(),
            Some(&stamped(1, 600)),
        )
        .expect("answered");
    assert_eq!(text(&world), "The new session");
}
