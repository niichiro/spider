// Each test binary takes a part of the support; the rest is another's.
#[allow(dead_code)]
mod support;

use spider_proto::spider::v1::{
    DeleteMessageRequest, EditMessageRequest, EventEnvelope, GetUserRequest, ListMembersRequest,
    Presence, SendMessageRequest, SetPreferenceRequest, SetPresenceRequest, SignInRequest,
    conversations_client::ConversationsClient, event_envelope::Event,
    messages_client::MessagesClient, users_client::UsersClient,
};
use spider_server::mock::{DemoAccount, demo_accounts};
use spider_server::{App, Config};
use tonic::{Code, Status};

use support::{MAIN, PASSWORD};
use support::{authorized, next, reason, server, sign_in_on, stamped, stream};

const LENA_EMAIL: &str = "lena@artek.example";
const MY_EMAIL: &str = "pavel@artek.example";

#[test]
fn the_demo_accounts_are_listed_with_what_they_sign_in_with() {
    let accounts = demo_accounts();
    assert_eq!(accounts.len(), 9);
    assert!(
        accounts.contains(&DemoAccount {
            email: MY_EMAIL.to_owned(),
            password: PASSWORD.to_owned(),
        }),
        "{accounts:?}"
    );
}

#[test]
fn a_refresh_trades_the_pair_in_and_the_traded_in_token_is_nobodys() {
    let app = App::new(&Config::default());
    let opened = app
        .sign_in(&SignInRequest {
            workspace_id: MAIN.into(),
            email: MY_EMAIL.into(),
            password: PASSWORD.into(),
        })
        .expect("signed in");
    let renewed = app.refresh(&opened.refresh_token).expect("renewed");
    assert_ne!(renewed.access_token, opened.access_token);
    assert_ne!(renewed.refresh_token, opened.refresh_token);
    assert!(renewed.access_expires_at_ms > 0);

    assert_eq!(
        app.refresh(&opened.refresh_token),
        Err(spider_server::error::Error::InvalidRefreshToken)
    );
}

#[tokio::test]
async fn the_members_are_listed_and_their_presence_is_set_over_the_wire() {
    let server = server().await;
    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    let mut users = UsersClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let listed = users
        .list_members(authorized(ListMembersRequest {}, &pavel))
        .await
        .expect("the members are listed")
        .into_inner()
        .members;
    assert_eq!(listed.len(), 9);
    assert!(listed.iter().any(|member| member.id == "pavel"));

    // Presence is set, and told of on the member's own stream.
    let mut his = stream(&server, &pavel, 0).await;
    assert!(matches!(next(&mut his).await.event, Some(Event::Ready(_))));
    users
        .set_presence(authorized(
            SetPresenceRequest {
                presence: i32::from(Presence::Away),
            },
            &pavel,
        ))
        .await
        .expect("away");
    let me = users
        .get_user(authorized(
            GetUserRequest {
                user_id: "pavel".into(),
            },
            &pavel,
        ))
        .await
        .expect("he is found")
        .into_inner();
    assert_eq!(me.presence, i32::from(Presence::Away));
    let told = next(&mut his).await;
    assert!(
        matches!(&told.event, Some(Event::PresenceChanged(who)) if who.member_id == "pavel" && who.presence == i32::from(Presence::Away)),
        "{told:?}"
    );

    let status = users
        .set_presence(authorized(SetPresenceRequest { presence: 99 }, &pavel))
        .await
        .expect_err("no such presence");
    assert_eq!(
        (status.code(), reason(&status)),
        (
            Code::InvalidArgument,
            spider_proto::spider::v1::Reason::InvalidArgument
        )
    );
}

#[tokio::test]
async fn a_preference_that_does_not_exist_is_not_set() {
    let server = server().await;
    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    let status = ConversationsClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .set_preference(authorized(
            SetPreferenceRequest {
                conversation_id: "general".into(),
                preference: 99,
                value: true,
            },
            &pavel,
        ))
        .await
        .expect_err("no such preference");
    assert_eq!(
        (status.code(), reason(&status)),
        (
            Code::InvalidArgument,
            spider_proto::spider::v1::Reason::InvalidArgument
        )
    );
}

#[tokio::test]
async fn a_message_is_edited_and_deleted_over_the_wire_as_everybody_is_told() {
    let server = server().await;
    let lena = sign_in_on(&server, LENA_EMAIL, MAIN).await;
    let mut hers = stream(&server, &lena, 0).await;
    assert!(matches!(next(&mut hers).await.event, Some(Event::Ready(_))));

    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let sent = messages
        .send_message(authorized(
            SendMessageRequest {
                conversation_id: "general".into(),
                thread_root_id: String::new(),
                client_message_id: "k-edit".into(),
                text: "Before".into(),
            },
            &pavel,
        ))
        .await
        .expect("sent")
        .into_inner();
    let edited = messages
        .edit_message(authorized(
            EditMessageRequest {
                message_id: sent.id.clone(),
                text: "After".into(),
            },
            &pavel,
        ))
        .await
        .expect("edited")
        .into_inner();
    assert_eq!(edited.text, "After");
    assert!(edited.edited_ms > 0);

    // An edit that does not go through, and why.
    let refused = async |request: EditMessageRequest, who: &spider_server::auth::AuthContext| {
        let status: Status = MessagesClient::connect(server.endpoint.clone())
            .await
            .expect("the server is reachable")
            .edit_message(authorized(request, who))
            .await
            .expect_err("not edited");
        (status.code(), reason(&status))
    };
    // Not by anybody else, nor into nothing, nor what is not there.
    let by_lena = refused(
        EditMessageRequest {
            message_id: sent.id.clone(),
            text: "Mine now".into(),
        },
        &lena,
    )
    .await;
    assert_eq!(
        by_lena,
        (
            Code::PermissionDenied,
            spider_proto::spider::v1::Reason::Forbidden
        )
    );
    let into_nothing = refused(
        EditMessageRequest {
            message_id: sent.id.clone(),
            text: "  ".into(),
        },
        &pavel,
    )
    .await;
    assert_eq!(
        into_nothing,
        (
            Code::InvalidArgument,
            spider_proto::spider::v1::Reason::InvalidArgument
        )
    );
    let nowhere = refused(
        EditMessageRequest {
            message_id: "nowhere".into(),
            text: "x".into(),
        },
        &pavel,
    )
    .await;
    assert_eq!(
        nowhere,
        (Code::NotFound, spider_proto::spider::v1::Reason::NotFound)
    );

    messages
        .delete_message(authorized(
            DeleteMessageRequest {
                message_id: sent.id.clone(),
            },
            &pavel,
        ))
        .await
        .expect("deleted");
    let status = messages
        .delete_message(authorized(
            DeleteMessageRequest {
                message_id: sent.id.clone(),
            },
            &lena,
        ))
        .await
        .expect_err("not hers to delete");
    assert_eq!(
        (status.code(), reason(&status)),
        (
            Code::PermissionDenied,
            spider_proto::spider::v1::Reason::Forbidden
        )
    );

    // Lena is told of all of it, in order — among what else the chat comes
    // to, as its counters move.
    let what = |told: &EventEnvelope| match &told.event {
        Some(Event::MessageNew(new)) => new.message.as_ref().map(|m| format!("new {}", m.text)),
        Some(Event::MessageUpdated(told)) => {
            told.message.as_ref().map(|m| format!("changed {}", m.text))
        }
        Some(Event::MessageDeleted(gone)) => Some(format!("deleted {}", gone.id)),
        _ => None,
    };
    let mut told = Vec::new();
    loop {
        let event = next(&mut hers).await;
        let gone = matches!(&event.event, Some(Event::MessageDeleted(_)));
        told.extend(what(&event));
        if gone {
            break;
        }
        assert!(told.len() < 10, "{told:?}");
    }
    assert_eq!(
        told,
        vec![
            "new Before".to_owned(),
            "changed After".to_owned(),
            format!("deleted {}", sent.id),
        ]
    );
}

#[tokio::test]
async fn a_member_is_away_again_once_their_stream_is_closed() {
    let server = server().await;
    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    // Offline, so that the keyboard is news; Lena is told from there on.
    UsersClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable")
        .set_presence(authorized(
            SetPresenceRequest {
                presence: i32::from(Presence::Offline),
            },
            &pavel,
        ))
        .await
        .expect("offline");
    let lena = sign_in_on(&server, LENA_EMAIL, MAIN).await;
    let mut hers = stream(&server, &lena, 0).await;
    assert!(matches!(next(&mut hers).await.event, Some(Event::Ready(_))));

    let his = stream(&server, &pavel, 0).await;
    let told = next(&mut hers).await;
    assert!(
        matches!(&told.event, Some(Event::PresenceChanged(who)) if who.member_id == "pavel" && who.presence == i32::from(Presence::Active)),
        "{told:?}"
    );
    drop(his);
    let told = next(&mut hers).await;
    assert!(
        matches!(&told.event, Some(Event::PresenceChanged(who)) if who.member_id == "pavel" && who.presence == i32::from(Presence::Away)),
        "{told:?}"
    );
}

#[tokio::test]
async fn a_member_too_far_behind_on_an_open_stream_is_told_to_start_over() {
    let server = server().await;
    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    let mut his = stream(&server, &pavel, 0).await;
    assert!(matches!(next(&mut his).await.event, Some(Event::Ready(_))));

    // More happens than the log of the member holds, while nobody reads.
    server.app.with_world(|world| {
        for step in 0..1100 {
            let presence = match step % 2 {
                0 => Presence::Away,
                _ => Presence::Active,
            };
            let _ = world.set_presence("lena", presence, None);
        }
    });
    let told = next(&mut his).await;
    assert!(
        matches!(told.event, Some(Event::ResyncRequired(_))),
        "{told:?}"
    );

    // The next stream starts from a snapshot, as the mark asks.
    let mut anew = stream(&server, &pavel, 0).await;
    let ready = next(&mut anew).await;
    assert!(
        matches!(&ready.event, Some(Event::Ready(ready)) if ready.conversations.iter().any(|chat| chat.id == "general")),
        "{ready:?}"
    );
}

#[tokio::test]
async fn what_a_request_is_stamped_with_reaches_the_world_over_the_wire() {
    let server = server().await;
    let pavel = sign_in_on(&server, MY_EMAIL, MAIN).await;
    let mine = server.app.with_world(|world| {
        world
            .send(&pavel, "general", "", "once", "Mine to edit".to_owned())
            .expect("posted")
            .message
    });
    let mut messages = MessagesClient::connect(server.endpoint.clone())
        .await
        .expect("the server is reachable");
    let edit = |text: &str| EditMessageRequest {
        message_id: mine.id.clone(),
        text: text.to_owned(),
    };

    // The later request comes first; the earlier one changes nothing.
    messages
        .edit_message(stamped(edit("What the later request says"), &pavel, 1, 7))
        .await
        .expect("edited")
        .into_inner();
    let told = messages
        .edit_message(stamped(edit("What the earlier request said"), &pavel, 1, 5))
        .await
        .expect("answered")
        .into_inner();
    assert_eq!(told.text, "What the later request says");

    // Without a stamp a request goes as before.
    let told = messages
        .edit_message(authorized(edit("Said by somebody else's tool"), &pavel))
        .await
        .expect("edited")
        .into_inner();
    assert_eq!(told.text, "Said by somebody else's tool");
}
