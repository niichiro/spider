//! Why the core could not go on. What only spoiled one call is a
//! [`Failure`](crate::Failure) there; an `Error` here ends the core.

/// What only an adapter knows of why it failed: the cache, the server. The
/// core shows it, with all that led to it, and does not sort it out.
pub type Behind = Box<dyn std::error::Error + Send + Sync + 'static>;

/// What stops the core. The UI is told of it and the client has to be
/// started again.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The data folder or the session file could not be reached.
    #[error("the data folder is out of reach: {0}")]
    Data(#[from] std::io::Error),
    /// The cache of the account could not be opened, or stopped taking
    /// what the server sent.
    #[error("the local cache is unusable: {0}")]
    Cache(#[source] Behind),
    #[error("the local cache could not be brought up to date: {0}")]
    Schema(#[source] Behind),
    /// The address the client was pointed at is no server address.
    #[error("{0} is no server address")]
    Server(String, #[source] Behind),
    #[error("the core could not be started: {0}")]
    Spawn(#[source] std::io::Error),
}
