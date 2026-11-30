# 2026-11-30 · NXS-279 · A v2 commit that touches only RFC text and decision files needs no new full gate

- Decided by: pm (on NXS-279, 2026-11-30)
- Why: the rule "merge a PR only when its head contains the current v2" guards against two changes that each pass alone and break together. A v2 commit that changes only `docs/rfc/` or `factory/decisions/` cannot break a build or a test. Gating every open PR again after each such commit costs a full run per PR for nothing. The PR's own `pull_request` run checks the merged tree, including `decisions --check`.
- Instead of: a new full gate on every open PR after each docs-only merge. The rule still applies whenever v2 has moved by any commit outside those two folders since the PR's full gate ran.
- Topics: merge, ci, pm
