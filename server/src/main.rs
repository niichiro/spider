//! Starts the Spider server on `host:port`, `127.0.0.1:50051` unless told
//! otherwise.

use std::net::SocketAddr;

use spider_server::{Config, DEFAULT_ADDR, serve};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();
    let addr: SocketAddr = match std::env::args().nth(1) {
        Some(arg) => arg
            .parse()
            .map_err(|_| anyhow::anyhow!("{arg} is not a host:port"))?,
        None => DEFAULT_ADDR,
    };
    // The server keeps nothing worth protecting: its accounts are for trying
    // the client out, and it says here how to get in.
    for (email, password) in spider_server::mock::demo_accounts() {
        println!("Demo account: {email} / {password}");
    }
    tracing::info!("Spider server listening on {addr}");
    serve(Config {
        addr,
        ..Config::default()
    })
    .await?;
    Ok(())
}
