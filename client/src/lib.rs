mod app;
mod rows;

#[cfg(feature = "test-hooks")]
pub use app::last_change_at;
pub use app::{StartError, build};
pub use spider_core::Options;

use tokio::runtime::Handle;

slint::include_modules!();

pub fn run(options: Options, runtime: &Handle) -> Result<(), StartError> {
    build(options, runtime)?.run().map_err(StartError::Window)
}
