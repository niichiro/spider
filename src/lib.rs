//! Spider client: the Slint UI in `ui/`, driven by a backend through the
//! wiring in `app`.

mod app;
mod mentions;
mod mock_backend;
mod presenter;

pub mod backend;
pub mod model;

pub use app::build;
pub use backend::{Backend, SignInError};
pub use mock_backend::MockBackend;

slint::include_modules!();

/// Starts the client on the mock backend.
pub fn run() -> Result<(), slint::PlatformError> {
    build(Box::new(MockBackend::new()))?.run()
}
