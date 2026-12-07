# 2026-12-07 · NXS-355 · nxs self-update lives in the nxs crate, not in the library seam

- Decided by: coder on NXS-355
- Why: Self-update replaces the installed binary and talks to the release origin over HTTP; an embedder that links the seam has neither a binary of ours to replace nor a reason to carry an HTTP client, so the updater is a module of `crates/nxs-v2` (`nxs_v2::self_update`), whose tests reach it as a library and through the binary.
- Instead of: a self-update module in `crates/seam`, or `nxs` calling v1's `nexus-flow-cli` updater, which knows a third ring (`alpha`) and restarts v1's sync service.
- Topics: self-update, release
