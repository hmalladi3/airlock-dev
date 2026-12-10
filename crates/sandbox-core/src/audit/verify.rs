//! Chain verification (AUD-VERIFY).

use std::path::Path;

/// Verification result for one log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyStatus {
    IntactSealed,
    Unsealed,
    InProgress,
    /// The first record that fails verification.
    Broken { seq: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyError {
    pub message: String,
}

/// Verify log bytes: chain, JCS form, duplicate keys, seal (AUD-VERIFY-002 to AUD-VERIFY-004).
pub fn verify_bytes(log: &[u8]) -> Result<VerifyStatus, VerifyError> {
    let _ = log;
    todo!("AUD-VERIFY-003")
}

/// Verify a log file, reporting `InProgress` while a live session holds its lock.
pub fn verify_file(path: &Path) -> Result<VerifyStatus, VerifyError> {
    let _ = path;
    todo!("AUD-VERIFY-001")
}

/// `airlock verify` exit code (AUD-VERIFY-001).
pub fn exit_code(result: &Result<VerifyStatus, VerifyError>) -> i32 {
    let _ = result;
    todo!("AUD-VERIFY-001")
}
