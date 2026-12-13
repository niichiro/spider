//! Failed sign-ins are counted per address, not per source: an address that
//! failed too many times lately has to wait before it may try again.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::time::Instant;

/// How long a failure counts, and how many of them close the door.
pub const ATTEMPT_WINDOW: Duration = Duration::from_secs(15 * 60);
pub const ATTEMPT_LIMIT: usize = 5;

#[derive(Default)]
struct Counted {
    failures: HashMap<String, Vec<Instant>>,
}

#[derive(Default)]
pub struct Attempts {
    counted: Mutex<Counted>,
}

impl Attempts {
    /// Whether `address` has to wait before it may try again.
    pub fn blocked(&self, address: &str) -> bool {
        self.recent(address).len() >= ATTEMPT_LIMIT
    }

    pub fn record(&self, address: &str) {
        let mut counted = self.lock();
        let failures = counted.failures.entry(address.to_owned()).or_default();
        failures.push(Instant::now());
    }

    /// A sign-in that went through forgives the earlier ones.
    pub fn forgive(&self, address: &str) {
        self.lock().failures.remove(address);
    }

    fn recent(&self, address: &str) -> Vec<Instant> {
        let since = Instant::now() - ATTEMPT_WINDOW;
        self.lock()
            .failures
            .get(address)
            .map(|failures| failures.iter().copied().filter(|at| *at > since).collect())
            .unwrap_or_default()
    }

    fn lock(&self) -> MutexGuard<'_, Counted> {
        self.counted.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
