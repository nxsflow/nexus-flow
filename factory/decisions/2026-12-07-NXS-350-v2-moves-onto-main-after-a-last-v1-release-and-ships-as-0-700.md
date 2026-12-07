# 2026-12-07 · NXS-350 · v2 moves onto main after a last v1 release and ships as 0.700

- Decided by: Carsten
- Why: v2 is far enough along, and the factory wants to leave v1. v1 publishes what it has not released yet once, as 0.225.0. Then v2 removes v1's crates (except what `nxs migrate` needs, NXS-208), moves onto `main` and is released as 0.700 under the release process adopted from NoCentralDB in NXS-350.
- Instead of: keeping v2 on its own branch until the GENESIS target state is reached, and cutting no release from it.
- Topics: branching, release, cut-over
- Supersedes: 2026-11-15-no-ticket-genesis-is-the-target-state-v2-merges-into-main-once-it-is-reached-and-v2-cuts-no-release.md
