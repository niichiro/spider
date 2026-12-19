/// Why an adapter failed, as only it knows; the core shows it and does not sort it out.
pub type AdapterError = Box<dyn std::error::Error + Send + Sync + 'static>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the data folder is out of reach: {0}")]
    Data(#[from] std::io::Error),
    #[error("the local cache is unusable: {0}")]
    Cache(#[source] AdapterError),
    #[error("the local cache could not be brought up to date: {0}")]
    Schema(#[source] AdapterError),
    #[error("{0} is no server address")]
    Server(String, #[source] AdapterError),
    #[error("the core could not be started: {0}")]
    Spawn(#[source] std::io::Error),
}
