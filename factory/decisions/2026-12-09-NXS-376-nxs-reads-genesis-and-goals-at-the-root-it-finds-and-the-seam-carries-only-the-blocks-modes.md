# 2026-12-09 · NXS-376 · nxs reads GENESIS.md and GOALS.md at the root it finds, and the seam carries only the block's modes

- Decided by: coder on NXS-376
- Why: RFC 0003, "`nxs prime`", names the block's keys `genesis` and `goals` but no seam symbol that reads the files. `PrimeBlock` gains `genesis` and `goals`, each `Option<PrimeMode>` (`Full` or `Pointer`), with `none` read as no key, since both print no part. `nxs prime` reads `factory/GENESIS.md` and `factory/GOALS.md` itself, at the repository's root found as RFC 0001 finds it (the nearest folder upward that holds `nexus-flow.toml`), the folder the engine reads the role file from; a file that cannot be read prints `text: null`. That keeps the seam to what the block says, with no new symbol for reading the team's files.
- Instead of: `SessionRole` carrying the files' texts, read by the engine with the role file; a new `Engine` symbol that names the checkout's root or reads a factory file; a `PrimeMode::None` variant beside an absent key
- Topics: prime, seam, roles
