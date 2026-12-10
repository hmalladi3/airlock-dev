//! Derives, from the vendored Public Suffix List, the domains that have public suffixes beneath
//! them without being one themselves (e.g. `amazonaws.com`). A wildcard on such a domain covers
//! shared hosting just like a wildcard on a suffix does (POL-NET-004, POL-NET-005, POL-NET-010).
//!
//! `data/psl-rules.txt` is the rule list of the pinned `psl` crate; refresh both together.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=data/psl-rules.txt");
    println!("cargo:rerun-if-changed=build.rs");
    let rules = std::fs::read_to_string("data/psl-rules.txt").expect("data/psl-rules.txt");
    // parent -> (has ICANN descendant, has private descendant)
    let mut parents: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for line in rules.lines().map(str::trim) {
        if line.is_empty() || line.starts_with("//") || line.starts_with('!') {
            continue;
        }
        let (name, wildcard) = match line.strip_prefix("*.") {
            Some(rest) => (rest, true),
            None => (line, false),
        };
        let Ok(ascii) = idna_like(name) else { continue };
        // Look up the rule itself (through a probe label for a wildcard rule) and keep it only if
        // the lookup lands on it, so the section is the rule's own.
        let probe = if wildcard { format!("probe.{ascii}") } else { ascii.clone() };
        let Some(found) = psl::suffix(probe.as_bytes()) else { continue };
        if found.as_bytes() != probe.as_bytes() {
            continue;
        }
        let typ = found.typ();
        let (icann, private) = match typ {
            Some(psl::Type::Icann) => (true, false),
            Some(psl::Type::Private) => (false, true),
            None => continue,
        };
        let labels: Vec<&str> = ascii.split('.').collect();
        // Proper ancestors of the rule; with a wildcard rule, the named domain itself too.
        let start = if wildcard { 0 } else { 1 };
        for i in start..labels.len() {
            let p = labels[i..].join(".");
            let e = parents.entry(p).or_insert((false, false));
            e.0 |= icann;
            e.1 |= private;
        }
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("psl_parents.rs");
    let mut f = std::fs::File::create(out).unwrap();
    writeln!(f, "/// Sorted (domain, has ICANN descendant, has private descendant).").unwrap();
    writeln!(f, "pub(crate) static PSL_PARENTS: &[(&str, bool, bool)] = &[").unwrap();
    for (k, (i, p)) in &parents {
        writeln!(f, "    ({k:?}, {i}, {p}),").unwrap();
    }
    writeln!(f, "];").unwrap();
}

/// The list's non-ASCII rules are in Unicode; `psl` matches punycode. Skip those (their parents
/// are TLDs that are suffixes themselves).
fn idna_like(name: &str) -> Result<String, ()> {
    if name.is_ascii() { Ok(name.to_ascii_lowercase()) } else { Err(()) }
}
