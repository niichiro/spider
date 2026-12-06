use super::MockBackend;
use super::seed::{LOUNGE, MAIN};
use crate::backend::{Backend, SignInError};
use crate::model::{ConversationKind, Preference, Session};

const ME: &str = "pavel";
const MY_EMAIL: &str = "pavel@artek.example";

fn signed_in() -> (MockBackend, Session) {
    let backend = MockBackend::new();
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

#[test]
fn an_email_in_the_scope_enters_its_workspace() {
    let backend = MockBackend::new();
    let session = backend
        .sign_in(MAIN, " Lena@artek.example ")
        .expect("in scope");
    assert_eq!(session.user_id, "lena");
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
        .conversations(LOUNGE, "lena")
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
        (ConversationKind::Direct, Some("lena"), "Product Designer")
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
    assert_eq!(flags_of("lena", "random"), Some((false, false)));
    assert_eq!(flags_of("lena", "general"), Some((false, false)));
}

#[test]
fn opening_a_chat_clears_what_was_unread() {
    let (mut backend, session) = signed_in();
    let random = chat_id(&backend, &session, "random");
    backend.mark_read(ME, &random);

    let state_of = |name: &str| {
        backend
            .conversations(&session.workspace_id, ME)
            .into_iter()
            .find(|c| c.name == name)
            .map(|c| (c.unread, c.mentions))
    };
    assert_eq!(state_of("random"), Some((0, 0)));
    // The other chats keep their counters.
    assert_eq!(state_of("announce"), Some((2, 0)));
}

#[test]
fn a_reply_joins_the_thread_of_its_root() {
    let (mut backend, session) = signed_in();
    let general = chat_id(&backend, &session, "general");
    let root = backend
        .history(&general)
        .into_iter()
        .find(|m| m.reactions.iter().any(|r| r.emoji == "👍"))
        .expect("root");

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
fn a_new_message_is_unread_for_everyone_else_and_counts_mentions() {
    let (mut backend, session) = signed_in();
    let general = chat_id(&backend, &session, "general");

    backend.send(&general, None, "lena", "Thanks @pavel and @timur!".into());

    let unread_of = |user: &str| {
        backend
            .conversations(&session.workspace_id, user)
            .into_iter()
            .find(|c| c.id == general)
            .map(|c| (c.unread, c.mentions))
    };
    assert_eq!(unread_of("pavel"), Some((1, 1)));
    assert_eq!(unread_of("timur"), Some((1, 1)));
    assert_eq!(unread_of("olga"), Some((1, 0)));
    assert_eq!(unread_of("lena"), Some((0, 0)));
}

#[test]
fn an_address_and_the_start_of_a_name_mention_nobody() {
    let (mut backend, session) = signed_in();
    let general = chat_id(&backend, &session, "general");
    backend.send(&general, None, ME, "mail@lena, and @tim: ping".into());

    let unread_of = |user: &str| {
        backend
            .conversations(&session.workspace_id, user)
            .into_iter()
            .find(|c| c.id == general)
            .map(|c| (c.unread, c.mentions))
    };
    assert_eq!(unread_of("lena"), Some((1, 0)));
    assert_eq!(unread_of("timur"), Some((1, 0)));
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
    assert_eq!(names_in("eng"), ["pavel", "timur", "ilya"]);
    assert_eq!(names_in("general").len(), 9);
    // A direct chat already addresses the only other person in it.
    assert!(names_in("Lena Mironova").is_empty());
    assert!(backend.mention_candidates("nope").is_empty());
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
