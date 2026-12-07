# 2026-12-07 · NXS-355 · The channel gate reads nxs self-update, and release/channels drops alpha

- Decided by: coder on NXS-355
- Why: NXS-350 put an alpha on no update channel, so `release/channels` lists `stable` and `beta`, and `cargo xtask channels check` compares it with the `CHANNELS` array of v2's `nxs self-update` and install.sh's `NXF_CHANNEL` line, the two copies that ship from `v2`; v1's copies in `crates/cli` keep `alpha` and are no longer read, since v1's ring ends with v1's binaries.
- Instead of: keeping `alpha` in `release/channels` and in install.sh's doc line while install.sh refuses it, or also editing v1's updater in `crates/cli`.
- Topics: self-update, release
