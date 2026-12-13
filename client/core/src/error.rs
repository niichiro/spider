//! Why the core could not go on. What only spoiled one call is a
//! [`Failure`](crate::Failure) there; an `Error` here ends the core.

/// What stops the core. The UI is told of it and the client has to be
/// started again.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The data folder, the session file or the cache of the account could
    /// not be reached.
    #[error("the data folder is out of reach: {0}")]
    Data(#[from] std::io::Error),
    /// The cache of the account could not be opened, or stopped taking
    /// what the server sent.
    #[error("the local cache is unusable: {0}")]
    Cache(#[from] rusqlite::Error),
    #[error("the local cache could not be brought up to date: {0}")]
    Schema(#[from] rusqlite_migration::Error),
    #[error("the cache knows everybody but the member it belongs to")]
    NoMember,
    /// The address the client was pointed at is no server address.
    #[error("{0} is no server address")]
    Server(String, #[source] tonic::transport::Error),
    #[error("the core could not be started: {0}")]
    Spawn(#[source] std::io::Error),
}
