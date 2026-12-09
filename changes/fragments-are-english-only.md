---
type: internal
tickets: [NXS-357]
---
Change fragments are written in English only, with a `type`, their `tickets` and the sections their type requires, and the `changes` check replaces `changelog-check`: a PR that touches what ships adds a new fragment unless it carries the `skip-changes` label. `cargo xtask version set` checks the fragments and no longer folds them into `release-notes.json`.
