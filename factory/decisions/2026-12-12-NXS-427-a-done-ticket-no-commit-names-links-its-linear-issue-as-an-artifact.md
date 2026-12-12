# 2026-12-12 · NXS-427 · A ticket done in Linear that no commit names is done, with its Linear issue as an artifact work link

- Decided by: pm
- Why: RFC 0002's `done` needs a work link. Most Done tickets have commits on main that name them, and each such commit becomes a `pr` or `branch` link, as RFC 0008 does for v1's closed items. In the snapshot of 2026-12-12, 77 of 371 Done tickets have no such commit, and most of those are answered owner questions whose outcome lives in Linear. The Linear issue is their result, so it is linked as an artifact. Linear said they are done, so `canceled` would be wrong. The report lists each as `done_without_commit`.
- Instead of: `done` without a work link, which breaks RFC 0002's rule that done needs one; and `canceled`, which is wrong for an answered question.
- Topics: tickets, migration, linear, git
