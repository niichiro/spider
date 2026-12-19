mod seed;
pub mod world;

pub(crate) use seed::passwords;
pub use seed::{DEMO_PASSWORD, DemoAccount, demo_accounts};
pub use world::World;
