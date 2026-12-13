//! The core against the real server, in this process, over real gRPC: from
//! the sign-in to a message read, with the network going away and coming
//! back in between.
//!
//! Time is the real one here. Two sides wait on it — the actors of the mock
//! and the timers of the core — and what goes between them is waited on for
//! real too.

mod back_and_forth;
mod opening;
mod own_thread;
mod reading;
mod sending;
mod signing;
mod stream;
mod support;
