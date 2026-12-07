# 2026-12-07 · NXS-357 · Every fix gets a fragment, and introduced says whether a release carried the bug

- Decided by: the owner, by adopting NoCentralDB's release process in NXS-350
- Why: the release notes list the bugs of the previous release of the same ring that are fixed now (NXS-350, plan item 6), so they need every fix with `introduced: cycle` or the newest release that shipped the bug, and filter by ring themselves. A fix to something no release carried is no longer left without a fragment. The rest of the old rule stays: a fragment is required by product impact, the paths that never ship need none (the allowlist in `xtask/src/changes.rs`, which now includes `factory/`), and any other change without product impact takes the `skip-changes` label, which replaces `skip-changelog`.
- Instead of: writing no fragment for a fix to something that never shipped publicly, as the old rule said.
- Topics: changelog, release
- Supersedes: 2026-11-15-no-ticket-changelog-scope.md
