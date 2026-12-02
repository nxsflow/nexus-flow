# 2026-12-01 · NXS-105 · A dependency already in Cargo.lock may be added in the ticket's own PR as its first commit

- Decided by: pm
- Why: when a crate is already in the lockfile, adding it to one more workspace crate changes only that crate's entry, by one line; a PR of its own would need the owner's approval just the same and a second full gate. So the ticket's PR adds it, alone in its first commit, names the added edge (here `nexus-flow-store` → `futures-core`) in its description, and waits for the owner's approval of the lockfile. A crate new to the lockfile still gets its own small PR first.
- Instead of: a separate dependency PR before the ticket's, as decision NEX-212 has it for every dependency a later ticket needs.
- Topics: crates, dependencies, v2
