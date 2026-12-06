//! Spider client: the Slint UI in `ui/`, driven by a backend through the
//! wiring in `app`.

mod app;
pub mod backend;
pub mod mock_backend;
pub mod model;
pub mod presenter;

pub use app::build;
pub use backend::{Backend, SignInError};
pub use mock_backend::MockBackend;

slint::include_modules!();

/// Starts the client on the mock backend.
pub fn run() -> Result<(), slint::PlatformError> {
    build(Box::new(MockBackend::new()))?.run()
}
