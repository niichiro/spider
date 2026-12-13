//! Passwords are kept as argon2id hashes and checked by verifying, never by
//! comparing. An address that is not known is checked against a stand-in
//! hash, so that the time a sign-in takes does not tell whether the address
//! exists.

use argon2::password_hash::Error as HashError;
use argon2::{Argon2, PasswordHasher, PasswordVerifier};

/// Random bytes in a salt.
const SALT_BYTES: usize = 16;

#[derive(Clone, Debug)]
pub struct PasswordHash(String);

impl PasswordHash {
    pub fn new(password: &str) -> Result<Self, HashError> {
        let mut salt = [0u8; SALT_BYTES];
        rand::fill(&mut salt);
        let hash = Argon2::default()
            .hash_password_with_salt(password.as_bytes(), &salt)?
            .to_string();
        Ok(Self(hash))
    }

    pub fn verify(&self, password: &str) -> bool {
        Argon2::default()
            .verify_password(password.as_bytes(), self.0.as_str())
            .is_ok()
    }
}

/// What everybody's password hashes to, by address.
#[derive(Debug, Default)]
pub struct Passwords {
    hashes: Vec<(String, PasswordHash)>,
    /// What an unknown address is checked against.
    stand_in: Option<PasswordHash>,
}

impl Passwords {
    /// Gives `password` to every address.
    pub fn uniform(addresses: impl IntoIterator<Item = String>, password: &str) -> Self {
        let hash = PasswordHash::new(password).expect("argon2id with a random salt never fails");
        Self {
            hashes: addresses
                .into_iter()
                .map(|address| (address, hash.clone()))
                .collect(),
            stand_in: Some(hash),
        }
    }

    /// Whether `address` signs in with `password`.
    pub fn check(&self, address: &str, password: &str) -> bool {
        match self.hashes.iter().find(|(known, _)| known == address) {
            Some((_, hash)) => hash.verify(password),
            None => {
                let stand_in = self
                    .stand_in
                    .as_ref()
                    .expect("the stand-in is set beside the hashes");
                // Verified for the time it takes, and for nothing else.
                let _ = stand_in.verify(password);
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Passwords;

    #[test]
    fn only_the_right_password_passes() {
        let passwords = Passwords::uniform(["lena@artek.example".to_owned()], "hunter2");
        assert!(passwords.check("lena@artek.example", "hunter2"));
        assert!(!passwords.check("lena@artek.example", "hunter3"));
    }

    #[test]
    fn an_unknown_address_is_refused() {
        let passwords = Passwords::uniform(["lena@artek.example".to_owned()], "hunter2");
        assert!(!passwords.check("nobody@artek.example", "hunter2"));
    }
}
