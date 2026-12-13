//! Where the member lands and what is opened: asked for too early,
//! not there, or taken away while it is open.

use super::support::{
    Door, GENERAL, LATE, LENA, LENA_EMAIL, MAIN, ME, MY_EMAIL, PASSWORD, RANDOM, Running,
    WITH_LENA, conversations, ids, kept_session, log_where, members, online, opened, sign_in,
    signed_chats_of, signed_in,
};
use spider_core::{
    Change, Command, Password,
    model::{Delivery, Message},
};
use spider_proto::spider::v1::{
    LeaveConversationRequest, SignInRequest, conversations_client::ConversationsClient,
};
use spider_server::Config;
use spider_server::mock::world::ChatKind;
use tonic::Request;
use tonic::metadata::MetadataValue;

#[tokio::test]
async fn a_chat_asked_for_before_its_list_came_is_shown_once_it_is() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    // Asked for at once, while the cache is new and lists nothing.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    // Nothing is held of it yet: an empty log, and no word of an error.
    let early = opened(&mut core).await;
    assert_eq!(early.conversation_id, WITH_LENA);
    assert!(early.messages.is_empty());
    assert!(!early.has_older);
    // The stream lists it: its last page is brought and shown.
    let shown = opened(&mut core).await;
    assert_eq!(shown.conversation_id, WITH_LENA);
    assert!(!shown.messages.is_empty());
    core.stop().await;
}

#[tokio::test]
async fn a_message_asked_for_before_its_chat_is_listed_waits_for_it_and_goes() {
    let (server, _app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(Command::SignIn {
        workspace_id: MAIN.into(),
        email: LENA_EMAIL.into(),
        password: Password::new(PASSWORD.into()),
    });
    // All at once, while the cache is new and lists nothing.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    for line in 1..=3 {
        core.ask(Command::Send {
            conversation_id: WITH_LENA.into(),
            thread_root_id: None,
            text: format!("Line {line}"),
        });
    }
    assert!(opened(&mut core).await.messages.is_empty());
    // The stream listed the chat: the lines are in its log, on their way in
    // the order they came.
    assert_eq!(opened(&mut core).await.conversation_id, WITH_LENA);
    let gone = |row: &Message| matches!(row.delivery(LENA), Some(Delivery::Sent | Delivery::Read));
    let mut sent: Vec<Message> = Vec::new();
    while sent.len() < 3 {
        let (upserted, _) = log_where(&mut core, |rows, _| rows.iter().any(gone)).await;
        for row in upserted {
            if gone(&row) && !sent.iter().any(|kept| kept.id == row.id) {
                sent.push(row);
            }
        }
    }
    sent.sort_by_key(|row| row.seq);
    let lines: Vec<&str> = sent.iter().map(|row| row.text.as_str()).collect();
    assert_eq!(lines, ["Line 1", "Line 2", "Line 3"]);
    core.stop().await;
}

#[tokio::test]
async fn a_chat_that_is_not_there_to_open_is_left_for_the_first_channel() {
    let (server, app) = spider_server::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    core.ask(Command::OpenConversation {
        id: "nowhere".into(),
    });
    assert_eq!(opened(&mut core).await.conversation_id, "nowhere");
    // The stream says what there is to open, and that is not one of it: the
    // member is put into the first channel instead.
    let first = signed_chats_of(&app)
        .into_iter()
        .find(|chat| matches!(chat.kind, ChatKind::Channel))
        .expect("a channel");
    let landed = opened(&mut core).await;
    assert_eq!(landed.conversation_id, first.id);
    assert!(!landed.messages.is_empty());
    core.stop().await;
}

/// The request as the member, by their token.
fn as_pavel<T>(message: T, token: &str) -> Request<T> {
    let mut request = Request::new(message);
    request.metadata_mut().insert(
        "authorization",
        MetadataValue::try_from(format!("Bearer {token}")).expect("a header value"),
    );
    request
}

#[tokio::test]
async fn a_chat_the_member_is_taken_out_of_is_left_for_the_first_channel() {
    let mut signed = signed_in().await;
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    let shown = opened(&mut signed.core).await;
    assert_eq!(shown.conversation_id, RANDOM);
    // The member leaves the chat from another device: the server takes them
    // out of it, and says so on their stream.
    let again = signed
        .app
        .sign_in(&SignInRequest {
            workspace_id: MAIN.into(),
            email: MY_EMAIL.into(),
            password: PASSWORD.into(),
        })
        .expect("signed in again");
    ConversationsClient::connect(format!("http://{}", signed.server))
        .await
        .expect("the server is reachable")
        .leave_conversation(as_pavel(
            LeaveConversationRequest {
                conversation_id: RANDOM.into(),
            },
            &again.access_token,
        ))
        .await
        .expect("the member leaves the chat");
    // The UI is told the chat is gone, and is put into the first channel.
    let gone = signed
        .core
        .until(|change| matches!(change, Change::ConversationRemoved(id) if id == RANDOM))
        .await;
    assert_eq!(
        gone.last(),
        Some(&Change::ConversationRemoved(RANDOM.into()))
    );
    let landed = opened(&mut signed.core).await;
    assert_eq!(landed.conversation_id, GENERAL);
    assert!(!landed.messages.is_empty());
    signed
        .core
        .hears_nothing_of(|change| matches!(change, Change::Failed(_)), LATE)
        .await;
    // It stays gone: started again, the chat is in no list, the member is in
    // the first channel, and the stream does not tell of it a second time.
    signed.core.stop().await;
    let mut again = Running::at(signed.door.at, signed.data.path()).await;
    assert!(
        matches!(again.next().await, Change::SignedIn { me, .. } if me.id == ME),
        "the start begins with the member the session is of"
    );
    members(&mut again).await;
    let chats = conversations(&mut again).await;
    assert!(!chats.iter().any(|chat| chat.id == RANDOM), "{chats:?}");
    assert_eq!(opened(&mut again).await.conversation_id, GENERAL);
    online(&mut again).await;
    again
        .hears_nothing_of(
            |change| matches!(change, Change::ConversationRemoved(_)),
            LATE,
        )
        .await;
    again.stop().await;
}

#[tokio::test]
async fn a_cache_that_cannot_be_opened_is_made_anew_and_the_member_is_in_all_the_same() {
    let first = signed_in().await;
    first.core.stop().await;
    // Something else wrote over the cache while the client was not running.
    let cache = kept_session(first.data.path()).cache(first.data.path());
    for part in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{part}", cache.display()));
    }
    std::fs::write(&cache, "no cache at all").expect("written over");

    let mut again = Running::at(first.door.at, first.data.path()).await;
    // The member is in — known by the session, and a moment later by
    // everybody as the server lists them.
    let known = members(&mut again).await;
    assert_eq!(
        known
            .iter()
            .map(|member| member.id.as_str())
            .collect::<Vec<_>>(),
        [ME]
    );
    let listed = members(&mut again).await;
    let me = listed
        .iter()
        .find(|member| member.id == ME)
        .expect("the member");
    assert_eq!(
        (me.name.as_str(), me.full_name.as_str(), me.title.as_str()),
        (
            first.me.name.as_str(),
            first.me.full_name.as_str(),
            first.me.title.as_str()
        ),
        "known again as they were"
    );
    assert_eq!(conversations(&mut again).await.len(), first.chats.len());
    let log = opened(&mut again).await;
    assert_eq!(log.conversation_id, GENERAL);
    assert_eq!(ids(&log.messages), ids(&first.landing.messages));
    again.stop().await;
}

#[tokio::test]
async fn a_chat_that_goes_while_another_is_open_leaves_the_open_one_where_it_is() {
    let mut signed = signed_in().await;
    // The member leaves a chat that is not the open one, from another device.
    let again = signed
        .app
        .sign_in(&SignInRequest {
            workspace_id: MAIN.into(),
            email: MY_EMAIL.into(),
            password: PASSWORD.into(),
        })
        .expect("signed in again");
    ConversationsClient::connect(format!("http://{}", signed.server))
        .await
        .expect("the server is reachable")
        .leave_conversation(as_pavel(
            LeaveConversationRequest {
                conversation_id: RANDOM.into(),
            },
            &again.access_token,
        ))
        .await
        .expect("the member leaves the chat");
    // It is told of as gone; the chat that is open is left where it is.
    signed
        .core
        .until(|change| matches!(change, Change::ConversationRemoved(id) if id == RANDOM))
        .await;
    signed
        .core
        .hears_nothing_of(|change| matches!(change, Change::Opened(_)), LATE)
        .await;
}
