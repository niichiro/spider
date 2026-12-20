mod app;
mod rows;

#[cfg(feature = "test-hooks")]
pub use app::last_change_at;
pub use app::{StartError, build};
pub use spider_core::Options;

slint::include_modules!();

pub fn run(options: Options) -> Result<(), StartError> {
    build(options)?.run().map_err(StartError::Window)
}
