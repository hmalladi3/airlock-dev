//! The OS secret store for `os-store:` sources and `airlock secret` (CRED-SRC-005, CLI-SEC).

/// The platform's store.
pub struct System;

impl sandbox_core::cred::source::OsStore for System {
    fn read(&self, service: &str, account: &str) -> Result<Vec<u8>, String> {
        let _ = (service, account);
        Err("the OS secret store is not available yet".into())
    }
}

impl crate::secret::SecretStore for System {
    fn available(&self) -> Result<(), String> {
        Err("the OS secret store is not available yet".into())
    }
    fn set(&self, _name: &str, _value: &[u8]) -> Result<(), String> {
        Err("the OS secret store is not available yet".into())
    }
    fn rm(&self, _name: &str) -> Result<(), String> {
        Err("the OS secret store is not available yet".into())
    }
}
