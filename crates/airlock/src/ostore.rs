//! The OS secret store for `os-store:` sources and `airlock secret` (CRED-SRC-005, CLI-SEC):
//! the login keychain on macOS, the Secret Service on Linux. The platform crates hold the
//! clients; this adapts them to CRED's `OsStore` and the CLI's `SecretStore`.

use std::ffi::OsString;

use crate::secret::SERVICE;

/// The platform's store. `bus` is the inherited `DBUS_SESSION_BUS_ADDRESS` (Linux only).
pub struct System {
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub bus: Option<OsString>,
}

impl System {
    pub fn new(env: &sandbox_core::policy::EnvSnapshot) -> System {
        System {
            bus: env
                .get("DBUS_SESSION_BUS_ADDRESS")
                .map(|v| v.to_os_string()),
        }
    }
}

#[cfg(target_os = "linux")]
impl System {
    fn client(&self) -> Result<sandbox_linux::secret_service::Client, String> {
        sandbox_linux::secret_service::Client::connect(self.bus.as_deref()).map_err(|e| match e {
            sandbox_linux::secret_service::Error::Unavailable(m) => {
                format!("{m}; {}", crate::secret::no_secret_service())
            }
            e => e.to_string(),
        })
    }
}

impl sandbox_core::cred::source::OsStore for System {
    // @spec CRED-SRC-005
    fn read(&self, service: &str, account: &str) -> Result<Vec<u8>, String> {
        #[cfg(target_os = "macos")]
        return sandbox_macos::keychain::read(service, account);
        #[cfg(target_os = "linux")]
        return self
            .client()?
            .read(service, account)
            .map_err(|e| e.to_string());
    }
}

impl crate::secret::SecretStore for System {
    fn available(&self) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return sandbox_macos::keychain::available();
        #[cfg(target_os = "linux")]
        return self.client().map(|_| ());
    }
    // @spec CLI-SEC-002, CLI-SEC-003
    fn set(&self, name: &str, value: &[u8]) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return sandbox_macos::keychain::set(SERVICE, name, value);
        #[cfg(target_os = "linux")]
        return self
            .client()?
            .store(&format!("airlock: {name}"), SERVICE, name, value)
            .map_err(|e| e.to_string());
    }
    // @spec CLI-SEC-006
    fn rm(&self, name: &str) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return sandbox_macos::keychain::remove(SERVICE, name);
        #[cfg(target_os = "linux")]
        return self
            .client()?
            .delete(SERVICE, name)
            .map_err(|e| e.to_string());
    }
}
