mod app;
pub mod auth;
pub mod error;
pub mod grpc;
pub mod mock;

pub use app::{
    App, BuildError, Config, DEFAULT_ADDR, StartError, State, build, serve, start_in_background,
};
