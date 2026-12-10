# 2026-12-05 · NXS-330 · The width is `COLUMNS` when set, else the terminal's through `terminal_size`, else 100

- Decided by: pm on NXS-330
- Why: the owner approved cutting titles to the real terminal width, which the standard library cannot read, so nxs-v2 takes `terminal_size` 0.3, the version already in Cargo.lock through nxs-ui (NXS-105 allows such a dependency in the ticket's PR). `COLUMNS` stays an override when it is set, and 100 is the width when neither gives one. `main.rs` reads both and hands the width to `run_in`, so tests name it
- Instead of: `COLUMNS` alone, which most shells do not export, so nearly every terminal would get a fixed 100
- Topics: cli-output, nxs, dependencies
