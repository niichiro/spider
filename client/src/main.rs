// Release builds are a GUI application without a console; debug keeps it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

use anyhow::{Context, bail};
use spider_core::Options;

const DEFAULT_SERVER: &str = "http://127.0.0.1:50051";

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();
    // The one runtime of the application: the core runs on it, the UI keeps this thread.
    let runtime = tokio::runtime::Runtime::new().context("the runtime could not be made")?;
    spider::run(options()?, runtime.handle()).context("Spider could not start")
}

/// `--server http://…` and `--data-dir <folder>`, each also with `=`.
fn options() -> anyhow::Result<Options> {
    let mut server = None;
    let mut data_dir = None;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        let (flag, value) = argument.split_once('=').map_or_else(
            || (argument.as_str(), None),
            |(flag, value)| (flag, Some(value.to_owned())),
        );
        let mut value_of = || -> anyhow::Result<String> {
            match value.clone().or_else(|| arguments.next()) {
                Some(value) if !value.starts_with("--") => Ok(value),
                _ => bail!("{flag} needs a value"),
            }
        };
        match flag {
            "--server" => server = Some(value_of()?),
            "--data-dir" => data_dir = Some(PathBuf::from(value_of()?)),
            other => bail!("unknown argument {other}"),
        }
    }
    Ok(Options {
        server: server.unwrap_or_else(|| DEFAULT_SERVER.to_owned()),
        data_dir: spider_core::paths::data_dir(data_dir.as_deref())?,
        ..Options::default()
    })
}
