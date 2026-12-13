//! The core of the Spider client: everything in it that is not the UI. It
//! keeps a cache of the workspace in SQLite beside the application, keeps
//! the cache in step with what the server streams, and tells the UI what
//! changed.
//!
//! The UI talks to it through [`Command`]s and [`Change`]s: it never waits
//! for the core, and the core never touches the UI.

pub mod api;
pub mod model;
pub mod paths;
pub mod session;

mod engine;
mod error;
mod store;
mod wire;

pub use api::Failure;
pub use engine::run;
pub use engine::{Change, Command, Connection, Core, Log, Options, Page, Password, Thread};
pub use error::Error;

/// How many messages a page holds: what the log of a chat starts with, and
/// what "Earlier messages" brings.
pub const PAGE: usize = 30;
