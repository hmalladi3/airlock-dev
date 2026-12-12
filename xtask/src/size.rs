//! Binary size budget (REL-BLD-004).

pub const LINUX_MAX: u64 = 12 * 1024 * 1024;
pub const UNIVERSAL2_MAX: u64 = 24 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Linux,
    Universal2,
}

/// `Err` names the binary, its size and the budget.
// @spec REL-BLD-004
pub fn check(kind: Kind, name: &str, bytes: u64) -> Result<(), String> {
    let max = match kind {
        Kind::Linux => LINUX_MAX,
        Kind::Universal2 => UNIVERSAL2_MAX,
    };
    if bytes <= max {
        return Ok(());
    }
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    Err(format!(
        "{name} is {:.2} MB, over the {} MB budget",
        mb(bytes),
        max / (1024 * 1024)
    ))
}
