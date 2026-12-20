use super::support::{
    Door, GENERAL, LATE, LENA, MAIN, ME, MY_EMAIL, PASSWORD, Running, WITH_LENA, chat_where, ids,
    kept_session, mine_got, nowhere, offline, online, only_the_cache_is_left, opened, refused_with,
    said_in, sign_in, sign_in_refused, signed_in, signed_in_on, still_open, told,
};
use jiff::{SignedDuration, Timestamp};
use spider_core::{
    Change, Command, ConnectivityStatus, Password,
    model::{Delivery, Preference, SignInError},
};
use spider_harness::Held;
use spider_server::Config;
use std::time::Duration;
use tokio::time::{sleep, timeout};

#[tokio::test]
async fn a_member_signs_in_and_is_put_into_the_workspace() {
    let signed = signed_in().await;
    assert_eq!(signed.me.id, ME);
    let main = signed
        .app
        .list_workspaces()
        .into_iter()
        .find(|space| space.id == MAIN)
        .expect("the space is on the list");
    assert_eq!(signed.workspace, main.name);
    let (in_space, chats_of_mine) = signed.app.with_world(|world| {
        (
            world
                .members
                .iter()
                .filter(|member| world.is_member(MAIN, &member.id))
                .count(),
            world
                .conversations
                .iter()
                .filter(|chat| chat.member_ids.iter().any(|member| member == ME))
                .count(),
        )
    });
    assert_eq!(
        (signed.members.len(), signed.chats.len()),
        (in_space, chats_of_mine)
    );
    assert!(signed.data.path().join("session.json").is_file());
}

#[tokio::test]
async fn a_sign_in_that_is_turned_away_says_why_and_keeps_no_session() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(server, data.path()).await;
    online(&mut core).await;
    core.ask(Command::SignIn {
        workspace_id: MAIN.into(),
        email: MY_EMAIL.into(),
        password: Password::new("not-the-password".into()),
    });
    assert!(refused_with(
        &core.next().await,
        SignInError::InvalidCredentials
    ));
    core.hears_nothing_of(|_| true, Duration::from_millis(300))
        .await;
    assert!(!data.path().join("session.json").exists());
}

#[tokio::test]
async fn a_lookup_of_the_server_that_answers_after_the_sign_in_leaves_the_session_alone() {
    let (server, app, holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    // The server is looked for as the core starts; its answer waits until the member is in.
    holds.hold(Held::Workspaces);
    let mut core = Running::at(door.at, data.path()).await;
    assert_eq!(core.next().await, Change::SignedOut);
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    // Held: neither the list nor the word that the server is there.
    core.hears_nothing_of(|_| true, Duration::from_millis(300))
        .await;
    core.ask(sign_in());
    online(&mut core).await;
    let chat = opened(&mut core).await;
    assert_eq!(chat.conversation_id, GENERAL);
    // The lookup answers now: it was asked before the session there is, and nothing of it is heard in it.
    holds.release(Held::Workspaces);
    let of_the_lookup =
        |change: &Change| matches!(change, Change::Workspaces(_) | Change::Connectivity(_));
    core.hears_nothing_of(of_the_lookup, LATE).await;
    // The stream goes on as it was.
    app.with_world(|world| {
        world
            .answer(LENA, GENERAL, "", "After the lookup answered".to_owned())
            .expect("posted");
    });
    let (upserted, _) = chat_where(&mut core, |upserted, _| {
        upserted
            .iter()
            .any(|row| row.text == "After the lookup answered")
    })
    .await;
    assert_eq!(upserted.len(), 1);
}

#[tokio::test]
async fn a_sign_in_that_cannot_reach_the_server_says_so() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    door.opens_to(nowhere().await);
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    assert_eq!(core.next().await, Change::SignedOut);
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Offline)
    );
    core.ask(sign_in());
    // The server is looked for on its own meanwhile: whether it answers is not what the sign-in says.
    assert!(refused_with(
        &sign_in_refused(&mut core).await,
        SignInError::Offline
    ));
    assert!(!data.path().join("session.json").exists());
}

#[tokio::test]
async fn a_sign_in_that_finds_the_server_gone_says_so_and_looks_for_it_again() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    // The member asks to be let in, and the server goes that very moment.
    door.opens_to(nowhere().await);
    core.ask(sign_in());
    assert!(refused_with(&core.next().await, SignInError::Offline));
    assert_eq!(
        core.next().await,
        Change::Connectivity(ConnectivityStatus::Offline)
    );
    assert!(!data.path().join("session.json").exists());
    door.opens_to(server);
    assert!(
        matches!(
            core.next_that(|change| matches!(change, Change::Workspaces(_)))
                .await,
            Change::Workspaces(_)
        ),
        "the spaces are listed again"
    );
    online(&mut core).await;
    core.ask(sign_in());
    assert!(matches!(core.next().await, Change::SignedIn { me, .. } if me.id == ME));
}

#[tokio::test]
async fn signing_out_ends_the_session_on_the_server_and_the_cache_stays_on_the_disk() {
    let mut signed = signed_in().await;
    let token = kept_session(signed.data.path()).access_token;
    signed.core.ask(Command::SignOut);
    signed
        .core
        .until(|change| *change == Change::SignedOut)
        .await;
    // The sign-in screen is where the member stands: the server is looked for again, as at the start.
    assert_eq!(
        signed.core.next().await,
        Change::Connectivity(ConnectivityStatus::Connecting)
    );
    online(&mut signed.core).await;
    only_the_cache_is_left(signed.data.path());
    let refused = spider_harness::stream_of(signed.server, &token, 0)
        .await
        .expect_err("the session is over");
    assert_eq!(
        spider_proto::failure::reason_of(&refused),
        Some(spider_proto::spider::v1::Reason::Unauthenticated)
    );
}

#[tokio::test]
async fn signing_out_is_done_at_once_while_the_server_still_holds_its_answer() {
    let mut signed = signed_in().await;
    signed.holds.hold(Held::SignOut);
    signed.core.ask(Command::SignOut);
    signed
        .core
        .until(|change| *change == Change::SignedOut)
        .await;
    signed.holds.release(Held::SignOut);
    online(&mut signed.core).await;
    only_the_cache_is_left(signed.data.path());
}

#[tokio::test]
async fn a_message_on_its_way_when_the_member_signs_out_is_taken_and_kept_for_the_next_time_in() {
    let mut signed = signed_in().await;
    let text = "Gone before the answer came";
    signed.holds.hold(Held::Message);
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: text.into(),
    });
    mine_got(&mut signed.core, Delivery::Sending).await;
    signed.core.ask(Command::SignOut);
    signed
        .core
        .until(|change| *change == Change::SignedOut)
        .await;
    // The screen of the sign-in is there, and nothing of the workspace is told of any more.
    signed
        .core
        .hears_nothing_of(
            |change| !matches!(change, Change::Connectivity(_)),
            Duration::from_millis(300),
        )
        .await;
    // In again at once: it waits for the message that is still with the server.
    signed.core.ask(sign_in());
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::SignedIn { .. }),
            Duration::from_millis(300),
        )
        .await;
    signed.holds.release(Held::Message);
    signed
        .core
        .until(|change| matches!(change, Change::SignedIn { .. }))
        .await;
    // Taken by the server meanwhile: it stands as sent, and is not sent again.
    let landed = opened(&mut signed.core).await;
    let mine: Vec<_> = landed.rows.iter().filter(|row| row.text == text).collect();
    assert_eq!(mine.len(), 1);
    assert!(matches!(
        mine[0].delivery,
        Some(Delivery::Sent | Delivery::Read)
    ));
    assert_eq!(
        said_in(GENERAL, &signed.app)
            .iter()
            .filter(|said| said.text == text)
            .count(),
        1
    );
}

#[tokio::test]
async fn a_sign_in_again_after_a_sign_out_lands_where_the_first_one_did() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let door = Door::to(server).await;
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(door.at, data.path()).await;
    online(&mut core).await;
    core.ask(sign_in());
    let first = opened(&mut core).await;
    core.ask(Command::SignOut);
    core.until(|change| *change == Change::SignedOut).await;
    online(&mut core).await;
    // The cache that stayed is taken as it is, and the member is put where
    // they were.
    core.ask(sign_in());
    let again = opened(&mut core).await;
    assert_eq!(again.conversation_id, first.conversation_id);
    assert_eq!(ids(&again.rows), ids(&first.rows));
    // A chat the cache never loaded is asked for once the stream is back;
    // until then it is what the cache holds, which is nothing.
    core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    core.until(|change| {
        matches!(change, Change::ChatOpened { conversation_id, ops, .. }
            if conversation_id == WITH_LENA && !told(ops).is_empty())
    })
    .await;
    core.stop().await;
}

#[tokio::test]
async fn a_sign_in_asked_for_while_the_sign_out_is_on_its_way_is_made_once_the_member_is_out() {
    let mut signed = signed_in().await;
    // The sign-out is on its way meanwhile.
    signed.holds.hold(Held::SignOut);
    signed.core.ask(Command::SignOut);
    signed.core.ask(sign_in());
    signed.core.ask(Command::OpenConversation {
        id: WITH_LENA.into(),
    });
    signed.holds.release(Held::SignOut);
    signed
        .core
        .until(|change| *change == Change::SignedOut)
        .await;
    // In again, and in the chat that was asked for before that.
    online(&mut signed.core).await;
    signed
        .core
        .until(|change| {
            matches!(change, Change::ChatOpened { conversation_id, ops, .. }
                if conversation_id == WITH_LENA && !told(ops).is_empty())
        })
        .await;
}

#[tokio::test]
async fn nothing_of_the_workspace_is_done_before_the_member_is_signed_in() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(server, data.path()).await;
    online(&mut core).await;

    core.ask(Command::OpenConversation { id: GENERAL.into() });
    core.ask(Command::ShowThread {
        root_id: "m1".into(),
    });
    core.ask(Command::HideThread);
    core.ask(Command::LoadOlder);
    core.ask(Command::LoadOlderReplies);
    core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Anybody there?".into(),
    });
    core.ask(Command::Retry {
        message_id: "m1".into(),
    });
    core.ask(Command::Discard {
        message_id: "m1".into(),
    });
    core.ask(Command::ToggleReaction {
        message_id: "m1".into(),
        emoji: ":tada:".into(),
    });
    core.ask(Command::TogglePreference {
        conversation_id: GENERAL.into(),
        preference: Preference::Muted,
    });
    core.ask(Command::OpenDirect {
        partner_id: LENA.into(),
    });
    core.ask(Command::Reading {
        thread_root_id: None,
        reading: true,
    });
    core.ask(Command::Typing {
        thread_root_id: None,
        typing: true,
    });
    core.ask(Command::SignOut);
    core.hears_nothing_of(|_| true, Duration::from_millis(500))
        .await;
    assert!(!data.path().join("session.json").exists());
}

#[tokio::test]
async fn a_sign_in_the_server_refuses_is_said_with_the_reason_it_gave() {
    let (server, app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    let mut core = Running::at(server, data.path()).await;
    online(&mut core).await;
    let lounge = app
        .list_workspaces()
        .into_iter()
        .find(|space| space.id != MAIN)
        .expect("a space the member is not of");

    let mut refused = async |workspace_id: &str, email: &str, password: &str| {
        core.ask(Command::SignIn {
            workspace_id: workspace_id.into(),
            email: email.into(),
            password: Password::new(password.into()),
        });
        core.next().await
    };
    assert!(refused_with(
        &refused("nowhere", MY_EMAIL, "not-the-password").await,
        SignInError::UnknownWorkspace
    ));
    // An address that is no address: said so before the space is looked at.
    assert!(refused_with(
        &refused(MAIN, "pavel-at-artek", PASSWORD).await,
        SignInError::InvalidEmail
    ));
    // The password is right, the space is not theirs: said to whoever got
    // the password right, by the name the sign-in screen lists the space under.
    assert!(refused_with(
        &refused(&lounge.id, MY_EMAIL, PASSWORD).await,
        SignInError::NotMember {
            email: MY_EMAIL.into(),
            workspace: lounge.name,
        }
    ));
    // With the password wrong, the same space says only that.
    assert!(refused_with(
        &refused(&lounge.id, MY_EMAIL, "not-the-password").await,
        SignInError::InvalidCredentials
    ));
    // Five wrong passwords for an address, and the right one is not looked
    // at any more.
    for _ in 0..4 {
        assert!(refused_with(
            &refused(MAIN, MY_EMAIL, "not-the-password").await,
            SignInError::InvalidCredentials
        ));
    }
    assert!(refused_with(
        &refused(MAIN, MY_EMAIL, PASSWORD).await,
        SignInError::TooManyAttempts
    ));
    assert!(!data.path().join("session.json").exists());
}

/// A server whose access tokens live shorter than the head start with which the core renews.
fn short_lived(seconds: u64) -> Config {
    Config {
        access_ttl: Duration::from_secs(seconds),
        ..Config::default()
    }
}

#[tokio::test]
async fn a_session_is_traded_in_before_its_token_dies_and_the_file_keeps_the_new_pair() {
    let mut signed = signed_in_on(short_lived(20)).await;
    let first = kept_session(signed.data.path());
    let traded = timeout(Duration::from_secs(19), async {
        loop {
            let kept = kept_session(signed.data.path());
            if kept.access_token != first.access_token {
                return kept;
            }
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the session is traded in before the token dies");
    assert_ne!(traded.refresh_token, first.refresh_token);
    // Not at once, and not over and over: a good while after the sign-in.
    assert!(
        traded
            .access_expires_at
            .duration_since(first.access_expires_at)
            >= SignedDuration::from_secs(14),
        "traded in {:?} after the sign-in",
        traded
            .access_expires_at
            .duration_since(first.access_expires_at)
    );
    assert!(
        first.access_expires_at > Timestamp::now(),
        "the first token was alive"
    );
    assert!(traded.access_expires_at > first.access_expires_at);
    // And the member goes on as if nothing had happened.
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Still here.".into(),
    });
    assert_eq!(
        mine_got(&mut signed.core, Delivery::Sent).await.text,
        "Still here."
    );
}

#[tokio::test]
async fn a_token_that_died_early_is_traded_in_and_the_call_goes_again() {
    let mut signed = signed_in_on(short_lived(10)).await;
    let first = kept_session(signed.data.path());
    // The first token dies on the server while the core goes on: the stream
    // stays open, and the core does not know.
    timeout(Duration::from_secs(14), async {
        while still_open(signed.server, &first.access_token).await {
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the first token dies");
    signed
        .core
        .hears_nothing_of(
            |change| {
                matches!(
                    change,
                    Change::Connectivity(_) | Change::SignedOut | Change::SignInFailed { .. }
                )
            },
            Duration::from_millis(300),
        )
        .await;
    // The next call finds it dead: the session is traded in, and the call is
    // made again.
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Still here.".into(),
    });
    assert_eq!(
        mine_got(&mut signed.core, Delivery::Sent).await.text,
        "Still here."
    );
    let traded = kept_session(signed.data.path());
    assert_ne!(traded.access_token, first.access_token);
    assert!(
        still_open(signed.server, &traded.access_token).await,
        "a token that lives"
    );
    assert_eq!(
        said_in(GENERAL, &signed.app)
            .iter()
            .filter(|row| row.text == "Still here.")
            .count(),
        1
    );
    signed
        .core
        .hears_nothing_of(
            |change| matches!(change, Change::SignedOut | Change::SignInFailed { .. }),
            LATE,
        )
        .await;
}

#[tokio::test]
async fn signing_out_while_the_server_is_away_ends_the_session_all_the_same() {
    let mut signed = signed_in().await;
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    signed.core.ask(Command::SignOut);
    // Ended here and now, though the server could not be told: the sign-in
    // screen is back, and the session is gone from the disk.
    assert_eq!(signed.core.next().await, Change::SignedOut);
    offline(&mut signed.core).await;
    only_the_cache_is_left(signed.data.path());
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Anybody there?".into(),
    });
    signed
        .core
        .hears_nothing_of(|_| true, Duration::from_millis(300))
        .await;
}

#[tokio::test]
async fn a_token_that_died_while_the_server_was_away_is_traded_in_and_the_stream_comes_back() {
    let mut signed = signed_in_on(short_lived(10)).await;
    let first = kept_session(signed.data.path());
    signed.door.opens_to(nowhere().await);
    offline(&mut signed.core).await;
    // Away long enough for the token to die on the server.
    timeout(Duration::from_secs(14), async {
        while still_open(signed.server, &first.access_token).await {
            sleep(Duration::from_millis(100)).await;
        }
    })
    .await
    .expect("the first token dies");
    signed.door.opens_to(signed.server);
    // The stream is refused with the dead token, the session is traded in,
    // and the stream opens with what came of it: the member is in still.
    online(&mut signed.core).await;
    assert_ne!(
        kept_session(signed.data.path()).access_token,
        first.access_token
    );
    signed.core.ask(Command::Send {
        conversation_id: GENERAL.into(),
        thread_root_id: None,
        text: "Still here.".into(),
    });
    assert_eq!(
        mine_got(&mut signed.core, Delivery::Sent).await.text,
        "Still here."
    );
}
