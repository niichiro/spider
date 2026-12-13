//! The core of the Spider client: everything in it that is not the UI. It
//! keeps a cache of the workspace in SQLite beside the application, keeps
//! the cache in step with what the server streams, and tells the UI what
//! changed.
//!
//! The UI holds the core as [`Core`], and talks to it through [`Command`]s
//! and [`Change`]s: it never waits for the core, and the core never touches
//! the UI.
//!
//! Inside, the logic stands between three ports — the UI's, the server's
//! and the cache's — and knows gRPC and SQLite only in what stands behind
//! the last two.

pub mod api;
pub mod model;
pub mod paths;
pub mod session;

mod engine;
mod error;
mod port;
mod store;
mod wire;

pub use engine::{Options, run, start};
pub use error::Error;
pub use port::{Change, Command, Connection, Core, Failure, Log, Page, Password, Reason, Thread};

/// How many messages a page holds: what the log of a chat starts with, and
/// what "Earlier messages" brings.
pub const PAGE: usize = 30;
