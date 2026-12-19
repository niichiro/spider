mod app;
mod mentions;
mod presenter;

pub use app::{StartError, build, last_change_at};
pub use spider_core::{Options, model};

slint::include_modules!();

pub fn run(options: Options) -> Result<(), StartError> {
    build(options)?.run().map_err(StartError::Window)
}
