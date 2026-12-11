# Vendored data

## `psl-rules.txt`

The Public Suffix List rules (<https://publicsuffix.org/>) exactly as shipped in the `psl` crate
version recorded in `psl-version` and pinned in `../Cargo.toml` (`data/rules.txt` in that crate); `../build.rs` fails the build if `Cargo.lock` links a different `psl`. `../build.rs` reads it to find
domains that have public suffixes beneath them (POL-NET-004, POL-NET-005, POL-NET-010); the
suffix lookups themselves go through the `psl` crate. Update the file whenever the `psl` pin
changes.

The Public Suffix List is licensed under the Mozilla Public License, v. 2.0
(<https://mozilla.org/MPL/2.0/>).
