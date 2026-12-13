//! Spider client: the Slint UI in `ui/`, driven by the core in `core/`
//! through the wiring in `app`. The thread of the UI holds models only; the
//! cache, the server and everything that waits on time are the core's. The
//! UI knows the core only as `spider_core::Core`: it asks, and never waits.

mod app;
mod mentions;
mod presenter;

pub use app::{StartError, build, heard_last};
/// What the core keeps of the workspace, for whoever stands in for the UI.
pub use spider_core::{Options, model};

slint::include_modules!();

/// Starts the client on the core.
pub fn run(options: Options) -> Result<(), StartError> {
    build(options)?.run().map_err(StartError::Window)
}
