# 2026-12-09 · NXS-354 · The hosted macOS lane runs nxs and the store

- Decided by: pm
- Why: the lane ran `nexus-run-host` and `nexus-run-session-claude` alone, which leave `v2` in NXS-354. `nxs` and `nexus-flow-store` are the v2 crates with `cfg(target_os = "macos")` code in `src/`, and running their suites on macOS is what exercises it; the drift gate cannot see such code, so they are named by hand as the run crates were. The lane and the `macos` label (NXS-410) keep their meaning.
- Instead of: retiring the lane, which leaves v2's macOS code compiled only by the self-hosted clippy on a push.
- Topics: ci, macos
