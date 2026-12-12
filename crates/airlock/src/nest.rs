//! Nested sessions (CLI-NEST).

use sandbox_core::policy::EnvSnapshot;

pub const VAR: &str = "AIRLOCK_SESSION";

/// `Err` is the message for exit 125.
// @spec CLI-NEST-002
pub fn check(env: &EnvSnapshot) -> Result<(), String> {
    match env.get(VAR) {
        Some(id) => Err(format!(
            "already inside airlock session {}",
            id.to_string_lossy()
        )),
        None => Ok(()),
    }
}
