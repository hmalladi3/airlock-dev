//! `airlock trust install|uninstall` (EGR-CMD).

/// Runs `security` and reports whether a GUI login session exists (macOS).
pub trait Keychain {
    fn run(&self, argv: &[String]) -> std::io::Result<(i32, String)>;
    fn gui_session(&self) -> bool;
}

/// `Ok(message)` or `Err(message)` (non-zero exit).
// @spec EGR-CMD-001, EGR-CMD-002, EGR-CMD-004
pub fn install(ca_pem_path: &std::path::Path, kc: &dyn Keychain) -> Result<String, String> {
    let _ = (ca_pem_path, kc);
    todo!()
}

// @spec EGR-CMD-003, EGR-CMD-004
pub fn uninstall(ca_der: &[u8], kc: &dyn Keychain) -> Result<String, String> {
    let _ = (ca_der, kc);
    todo!()
}

/// Whether `ca_der` is in the login keychain.
pub fn installed(ca_der: &[u8], kc: &dyn Keychain) -> bool {
    let _ = (ca_der, kc);
    todo!()
}

/// `airlock trust rotate`: a new CA, the trust dir rebuilt, and the keychain entry replaced if
/// the old CA was installed.
// @spec EGR-CA-003
pub fn rotate(state_dir: &std::path::Path, trust_dir: &std::path::Path, user: &str, hostname: &str, kc: &dyn Keychain) -> Result<String, String> {
    let _ = (state_dir, trust_dir, user, hostname, kc);
    todo!()
}
