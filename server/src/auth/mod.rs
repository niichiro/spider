//! Signing in: passwords, sessions, and the layer that tells who is calling.

pub mod attempts;
pub mod layer;
pub mod password;
pub mod sessions;

pub use attempts::Attempts;
pub use layer::{AuthLayer, require};
pub use sessions::Sessions;

/// Who makes a call: the member, in the workspace they signed into, with the
/// access token they came with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthContext {
    pub user_id: String,
    pub workspace_id: String,
    pub access_token: String,
}
