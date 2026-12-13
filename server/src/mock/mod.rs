//! The mock: a world in memory, seeded with enough to exercise every screen,
//! whose members play along with whoever is at the keyboard.

pub mod actors;
mod seed;
pub mod world;

pub use world::World;

use std::sync::OnceLock;

use crate::auth::password::Passwords;

/// The password of every mock account. The server is for trying the client
/// out; it keeps nothing worth protecting.
pub const DEMO_PASSWORD: &str = "spider-demo";

/// The addresses that can sign in, with what they sign in with.
pub fn demo_accounts() -> Vec<(String, String)> {
    seed::members()
        .into_iter()
        .map(|member| (member.email, DEMO_PASSWORD.to_owned()))
        .collect()
}

/// Hashing is slow by design, so every mock account's hash is made once.
pub fn passwords() -> &'static Passwords {
    static PASSWORDS: OnceLock<Passwords> = OnceLock::new();
    PASSWORDS.get_or_init(|| {
        Passwords::uniform(
            seed::members().into_iter().map(|member| member.email),
            DEMO_PASSWORD,
        )
    })
}
