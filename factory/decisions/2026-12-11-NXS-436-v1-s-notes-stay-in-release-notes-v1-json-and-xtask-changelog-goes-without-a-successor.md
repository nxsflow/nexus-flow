# 2026-12-11 · NXS-436 · v1's notes stay in release-notes/v1.json, and xtask changelog goes without a successor

- Decided by: coder on NXS-436
- Why: the website changelog reads `release-notes/` since NXS-435, and the notes of 0.225.0 and earlier are frozen in `release-notes/v1.json`, which it lists below v2's releases; that is where a user finds them. The repository-root `release-notes.json` had no new entry since 0.225.0 (NXS-357), and its last reader was `cargo xtask changelog` (`show`, `migration-guide`, `rerender`), with pr-checks' `rerender --check` on every PR. Both go. Nothing replaces `show` or `migration-guide`: v2's notes are the curated `release-notes/X.Y.Z.md`, which `nxs release-notes` prints (NXS-415), and a frozen file needs no check that its notes still render.
- Instead of: keeping the root file and the command as a second copy of v1's history, which a PR check would keep re-verifying although nothing writes it; or porting `show` and `migration-guide` to read `release-notes/v1.json`, for a history no release adds to.
- Topics: changelog, release, xtask
