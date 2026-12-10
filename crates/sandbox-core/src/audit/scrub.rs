//! The scrubber (AUD-SCRUB).

/// Redacts registered credential values in all their encodings, well-known token formats, and
/// secret-bearing argv values.
#[derive(Debug, Default, Clone)]
pub struct Scrubber {}

impl Scrubber {
    pub fn new() -> Scrubber {
        Scrubber {}
    }

    /// Register a CRED-managed value (AUD-SCRUB-002, AUD-SCRUB-003). Values under 8 bytes are
    /// not matched by substring.
    pub fn add_secret(&mut self, name: &str, value: &[u8]) {
        let _ = (name, value);
        todo!("AUD-SCRUB-002")
    }

    /// Apply registered values and pattern detectors (AUD-SCRUB-004, AUD-SCRUB-005).
    pub fn scrub_str(&self, s: &str) -> String {
        let _ = s;
        todo!("AUD-SCRUB-004")
    }

    /// Apply the argv structural rules, then [`Scrubber::scrub_str`] (AUD-SCRUB-006).
    pub fn scrub_argv(&self, argv: &[String]) -> Vec<String> {
        let _ = argv;
        todo!("AUD-SCRUB-006")
    }
}
