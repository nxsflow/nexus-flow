# 2026-11-29 · NEX-266 · cargo-deny checks unmaintained and unsound advisories on every crate

- Decided by: pm, on the coder's finding
- Why: cargo-deny 0.22.0 narrowed the `unmaintained` default to the workspace's direct dependencies (0.19 did the same for `unsound`), which silently hid advisories on shipped transitive crates. deny.toml now sets both to `all`, `cargo xtask deps exceptions` refuses it without them, and both workflows pin cargo-deny 0.22.2. RUSTSEC-2026-0486 was fixed by moving only rustix's lock entry to 1.1.6, by hand, because `cargo update --precise` also moved windows-sys down for six unrelated crates.
- Instead of: removing the five exceptions cargo-deny reported as `advisory-not-detected`, which would have dropped advisories on crates that still ship from the record for good
- Topics: dependencies, security, ci
