# Release checklist

Before tagging `vX.Y.Z` on `main`:

1. `CHANGELOG.md`: move *Unreleased* to the new version with today's date; bump
   `workspace.package.version` in `Cargo.toml`.
2. On both reference hardware machines (`docs/bench.md`), from a clean release build:
   `make bench` then `make bench-check` (unrelaxed). Both must pass; update the README's
   Benchmarks table with the new numbers and record each machine's OS build.
3. `cargo xtask compat --mode live` on macOS and one Linux distro; any new failure is either fixed
   or documented in the README.
4. `cargo deny check`, `cargo xtask spec-check`, and CI green on the release commit.
5. Tag, push the tag, and approve the `release` environment when the workflow pauses.
6. After the workflow: check the smoke-test jobs, merge the Homebrew tap PR, and verify one
   download by hand with `minisign -Vm SHA256SUMS -P <key>`.
