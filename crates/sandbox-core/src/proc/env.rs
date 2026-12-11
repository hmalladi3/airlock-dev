//! The agent's environment (PROC-SPAWN-009) and scrubbing the supervisor's own (PROC-SPAWN-010).

use std::ffi::{OsStr, OsString};

/// Which component contributed a variable. Later sources override earlier ones and the
/// inherited environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvSource {
    Proxy,
    Credentials,
    Platform,
    Cli,
}

/// Build the agent's environment: `inherited` minus every variable `strip` selects, plus
/// `contributions` applied in [`EnvSource`] order. The result keeps the inherited order, with
/// new variables appended in contribution order.
// @spec PROC-SPAWN-009
pub fn build_agent_env(
    inherited: &[(OsString, OsString)],
    strip: &dyn Fn(&OsStr) -> bool,
    contributions: &[(EnvSource, String, String)],
) -> Vec<(OsString, OsString)> {
    let mut out: Vec<(OsString, OsString)> = vec![];
    for (k, v) in inherited {
        if strip(k) {
            continue;
        }
        match out.iter_mut().find(|(n, _)| n == k) {
            Some(e) => e.1 = v.clone(),
            None => out.push((k.clone(), v.clone())),
        }
    }
    let mut ordered: Vec<&(EnvSource, String, String)> = contributions.iter().collect();
    ordered.sort_by_key(|c| c.0);
    for (_, k, v) in ordered {
        let k = OsString::from(k);
        let v = OsString::from(v);
        match out.iter_mut().find(|(n, _)| *n == k) {
            Some(e) => e.1 = v,
            None => out.push((k, v)),
        }
    }
    out
}

/// Overwrite the supervisor's initial environment strings in place (the memory `environ`
/// pointed at when the process started), so other same-uid processes reading this process's
/// environment see no values. Call after the agent's environment has been built from a copy.
///
/// # Safety
/// No other thread may read the environment concurrently.
// @spec PROC-SPAWN-010
pub unsafe fn scrub_initial_environ() {
    #[cfg(target_os = "linux")]
    {
        // `/proc/<pid>/environ` reads mm->env_start..env_end: zero exactly that range.
        if let Ok(stat) = std::fs::read_to_string("/proc/self/stat") {
            let rest = stat.rsplit(')').next().unwrap_or("");
            let f: Vec<&str> = rest.split_whitespace().collect();
            // Fields 50 and 51 of stat; `rest` starts at field 3.
            if let (Some(a), Some(b)) = (f.get(47), f.get(48))
                && let (Ok(start), Ok(end)) = (a.parse::<usize>(), b.parse::<usize>())
                && end > start
            {
                unsafe { std::ptr::write_bytes(start as *mut u8, 0, end - start) };
                return;
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            fn _NSGetEnviron() -> *mut *mut *mut libc::c_char;
        }
        let mut p = unsafe { *_NSGetEnviron() };
        if p.is_null() {
            return;
        }
        unsafe {
            while !(*p).is_null() {
                let s = *p;
                let n = libc::strlen(s);
                std::ptr::write_bytes(s, 0, n);
                p = p.add(1);
            }
        }
    }
}
