# 2026-12-23 · NXS-605 · Without nexus-flow.toml the setup writes the stage and the account once the space is found or created

- Decided by: coder on NXS-605
- Why: NXS-588 writes `[sync] stage` before leg 2 so a failed pairing keeps it, and `[sync] account` at the end of the setup. A checkout whose `nexus-flow.toml` names no space has no file to write into before the space is known, and nxs never writes a file that names no repository space. So the find step writes the file with the space, then the stage of the device's sign-in and the account it is in, and `setup.stage_written` counts that write; a setup that fails before then leaves no file, and the next `nxs sync` runs the setup again. The line `nexus-flow.toml names it: commit it` covers all three, so the setup prints no second line for the account there.
- Instead of: a `nexus-flow.toml` holding only `[sync]`, which every reader refuses as naming no space; writing the stage only on a later sync.
- Topics: sync, config
