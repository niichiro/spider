use super::support::{WHILE, heed, sign_in};
use spider_core::{Change, ConnectivityStatus, Options, start};
use spider_server::Config;
use tokio::{runtime::Handle, time::timeout};

#[tokio::test]
async fn the_core_hands_every_change_over_to_the_ui_and_ends_when_the_ui_lets_go() {
    let (server, _app, _holds) = spider_harness::start_in_background(Config::default())
        .await
        .expect("the server starts");
    let data = tempfile::tempdir().expect("a folder of its own");
    // The core makes the folder of its data where there is none.
    let data_dir = data.path().join("of-the-client");
    let (core, mut changes) = start(
        &Handle::current(),
        Options {
            server: format!("http://{server}"),
            data_dir: data_dir.clone(),
            ..Options::default()
        },
    );
    let change = heed(&mut changes, |change| {
        matches!(change, Change::Connectivity(ConnectivityStatus::Online))
    })
    .await;
    assert_eq!(change, Change::Connectivity(ConnectivityStatus::Online));
    core.ask(sign_in());
    let mut let_in = false;
    heed(&mut changes, |change| {
        let_in |= matches!(change, Change::SignedIn { .. });
        let_in && matches!(change, Change::Workspaces(_))
    })
    .await;
    assert!(data_dir.join("session.json").is_file());
    // The UI letting go of the core ends it: what was told before is still
    // there to be taken, and then the channel closes, and nothing more comes.
    drop(core);
    let ended = timeout(WHILE, async { while changes.recv().await.is_some() {} }).await;
    assert!(ended.is_ok(), "the core ends and tells nothing more");
}

#[tokio::test]
async fn a_core_that_cannot_go_on_tells_the_ui_so_and_nothing_more() {
    let data = tempfile::tempdir().expect("a folder of its own");
    let (_core, mut changes) = start(
        &Handle::current(),
        Options {
            server: "not an address".into(),
            data_dir: data.path().to_path_buf(),
            ..Options::default()
        },
    );
    let change = heed(&mut changes, |_| true).await;
    assert!(
        matches!(&change, Change::CoreFailed(why) if why.contains("not an address")),
        "{change:?}"
    );
    let ended = timeout(WHILE, async { while changes.recv().await.is_some() {} }).await;
    assert!(ended.is_ok(), "the core ended");
}
