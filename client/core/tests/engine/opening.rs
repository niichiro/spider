use super::support::{
    Door, GENERAL, LATE, MAIN, ME, MY_EMAIL, OLGA, PASSWORD, RANDOM, Running, WITH_LENA, chat_gone,
    chats_listed, ids, members, online, opened, sign_in, signed_chats_of, signed_in, takes_out,
    tells_of,
};
use spider_core::{Change, Command, ConnectivityStatus, ConversationRow, model::ConversationKind};
use spider_harness::Held;
use spider_proto::spider::v1::{
    LeaveConversationRequest, SignInRequest, conversations_client::ConversationsClient,
};
use spider_server::Config;
use spider_server::mock::world::ConversationKind as ServerConversationKind;
use tonic::Request;
use tonic::metadata::MetadataValue;

/// The guard of the intent to open a direct chat: the answer must not open it over a later move.
#[tokio::test]
async fn a_direct_chat_asked_for_is_not_opened_once_the_member_moved_elsewhere() {
    let mut signed = signed_in().await;
    // The server holds its word of the direct chat while the member goes elsewhere.
    signed.holds.hold(Held::OpenDirect);
    signed.core.ask(Command::OpenDirect {
        partner_id: OLGA.into(),
    });
    signed
        .core
        .ask(Command::OpenConversation { id: RANDOM.into() });
    signed
        .core
        .until(
            |change| matches!(change, Change::ChatOpened { conversation_id, .. } if conversation_id == RANDOM),
        )
        .await;
    signed.holds.release(Held::OpenDirect);
    // The chat with Olga is new: it is told of in the list all the same.
    let with_olga = |chat: &ConversationRow| chat.partner_id == OLGA;
    signed
        .core
        .next_that(|change| tells_of(change, with_olga))
        .await;
    let with_olga = signed
        .core
        .on_screen
        .directs
        .iter()
        .find(|chat| with_olga(chat))
        .expect("the chat is listed")
        .id
        .clone();
    // The member stays where they went.
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::ChatOpened { conversation_id, .. } if conversation_id.as_str() == with_olga),
            LATE,
        )
        .await;
}

#[tokio::test]
async fn a_chat_asked_for_before_its_list_came_is_shown_once_it_is() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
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
    // Nothing is held of it yet: an empty chat, and no word of an error.
    let early = opened(&mut core).await;
    assert_eq!(early.conversation_id, WITH_LENA);
    assert!(early.rows.is_empty());
    assert!(!early.has_older);
    let shown = opened(&mut core).await;
    assert_eq!(shown.conversation_id, WITH_LENA);
    assert!(!shown.rows.is_empty());
    core.stop().await;
}

#[tokio::test]
async fn a_chat_that_is_not_there_to_open_is_left_for_the_first_channel() {
    let (server, app, _holds) = spider_harness::start_in_background(Config::default())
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
        .find(|chat| matches!(chat.kind, ServerConversationKind::Channel))
        .expect("a channel");
    let landed = opened(&mut core).await;
    assert_eq!(landed.conversation_id, first.id);
    assert!(!landed.rows.is_empty());
    core.stop().await;
}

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
    chat_gone(&mut signed.core, RANDOM).await;
    let landed = opened(&mut signed.core).await;
    assert_eq!(landed.conversation_id, GENERAL);
    assert!(!landed.rows.is_empty());
    signed
        .core
        .hears_nothing_of(|change| matches!(change, Change::CoreFailed(_)), LATE)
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
    let chats = chats_listed(&mut again).await;
    assert!(!chats.iter().any(|chat| chat.id == RANDOM), "{chats:?}");
    assert_eq!(opened(&mut again).await.conversation_id, GENERAL);
    online(&mut again).await;
    again.hears_nothing_of(takes_out, LATE).await;
    again.stop().await;
}

#[tokio::test]
async fn a_member_out_of_every_channel_is_open_on_nothing_now_and_at_the_next_start() {
    let mut signed = signed_in().await;
    // The member leaves their channels from another device; the one that is
    // open goes last, and nothing is left to take its place.
    let other_device = signed
        .app
        .sign_in(&SignInRequest {
            workspace_id: MAIN.into(),
            email: MY_EMAIL.into(),
            password: PASSWORD.into(),
        })
        .expect("signed in on the other device");
    let open = signed.landing.conversation_id.clone();
    let mut channels: Vec<String> = signed_chats_of(&signed.app)
        .into_iter()
        .filter(|chat| matches!(chat.kind, ServerConversationKind::Channel))
        .map(|chat| chat.id)
        .collect();
    channels.sort_by_key(|id| id == &open);
    for gone in channels {
        ConversationsClient::connect(format!("http://{}", signed.server))
            .await
            .expect("the server is reachable")
            .leave_conversation(as_pavel(
                LeaveConversationRequest {
                    conversation_id: gone.clone(),
                },
                &other_device.access_token,
            ))
            .await
            .expect("the member leaves the channel");
        chat_gone(&mut signed.core, &gone).await;
    }
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::ChatOpened { .. } | Change::CoreFailed(_)),
            LATE,
        )
        .await;
    // Started again, the channel that was open is not come back to: the
    // member is in on nothing, before and after the server is heard.
    signed.core.stop().await;
    let mut again = Running::at(signed.door.at, signed.data.path()).await;
    assert!(
        matches!(again.next().await, Change::SignedIn { me, .. } if me.id == ME),
        "the start begins with the member the session is of"
    );
    members(&mut again).await;
    let chats = chats_listed(&mut again).await;
    assert!(
        !chats
            .iter()
            .any(|chat| chat.kind == ConversationKind::Channel),
        "{chats:?}"
    );
    let unwanted =
        |change: &Change| matches!(change, Change::ChatOpened { .. } | Change::CoreFailed(_));
    // Up to the server being heard, and after it.
    let heard = again
        .until(|change| matches!(change, Change::Connectivity(ConnectivityStatus::Online)))
        .await;
    assert!(!heard.iter().any(unwanted), "{heard:?}");
    again.hears_nothing_of(unwanted, LATE).await;
    again.stop().await;
}

#[tokio::test]
async fn a_cache_that_cannot_be_opened_is_made_anew_and_the_member_is_in_all_the_same() {
    let first = signed_in().await;
    first.core.stop().await;
    // Something else wrote over the cache while the client was not running.
    let cache = first.data.path().join(format!("spider-{ME}@{MAIN}.sqlite"));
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
    assert_eq!(chats_listed(&mut again).await.len(), first.chats.len());
    let chat = opened(&mut again).await;
    assert_eq!(chat.conversation_id, GENERAL);
    assert_eq!(ids(&chat.rows), ids(&first.landing.rows));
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
    chat_gone(&mut signed.core, RANDOM).await;
    signed
        .core
        .hears_nothing_of(|change| matches!(change, Change::ChatOpened { .. }), LATE)
        .await;
}
