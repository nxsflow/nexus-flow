# 2026-12-05 · NXS-330 · The pretty format's width is `COLUMNS`, else 100, read only in `main.rs`

- Decided by: coder on NXS-330
- Why: the standard library cannot ask a terminal for its width, and adding a crate needs pm's and the owner's review of Cargo.toml and Cargo.lock. `main.rs` reads the width and hands it to `run_in` in `Terminal`, so reading it from the terminal later changes only `main.rs`
- Instead of: adding `terminal_size` (already in Cargo.lock through nxs-ui) in this PR without asking
- Topics: cli-output, nxs, dependencies
