//! `make bench-check` (REL-BENCH-003).

/// The HLD bars.
pub const STARTUP_P50_MS: f64 = 1.5;
pub const ADDED_P99_MS: f64 = 1.0;
pub const IDLE_RSS_MB: f64 = 15.0;

/// Compare a `bench/results/*.json` run against the bars, each multiplied by `relax`.
/// Returns the misses, one line each.
// @spec REL-BENCH-003
pub fn check(results: &serde_json::Value, relax: f64) -> Result<Vec<String>, String> {
    let _ = (results, relax);
    todo!()
}
