# 2026-12-08 · NXS-154 · The shapes of nxs status draft that RFC 0007 leaves open

- Decided by: pm, on coder's proposal
- Why: RFC 0007 ("Writing a note", "Reading notes") leaves these agent-visible shapes of `nxs status draft` open.
  1. `nxs status draft` takes `--now <time>`, as `nxs ticket next` does, and `DraftOptions` has `now`. It is the draft's `until`, now by default, so a draft can be repeated byte for byte.
  2. A line's `text` is its target's title, on one line and cut to 200 characters. The writer rewrites it.
  3. `decided` holds the decisions dated from the day `since` falls on to the day `until` falls on, both days included, in the note's time zone. A decision record has no creation time, only its `date` (`YYYY-MM-DD`), so the half-open rule NXS-152 uses for closes (`since < closedAt <= until`) cannot apply. A decision can therefore appear in two notes in a row. Counting only the days after the one `since` falls on would miss a decision dated that day after the previous note was written.
  4. The lines are in the order of each read. `changed` holds the tickets closed in the period, by `closedAt`, then the tickets that changed in the period and are not closed, by `updatedAt`, ties in key order. `waits` is the owner's queue in its order, with `open: true`. The lines of every other kind have `open: null`.
  5. `repository` is `null` when the checkout has no `origin` remote.
  6. A decision target is `{ "kind": "decision", "id", "label", "space": null, "handle", "in_force", "state": "ok" }`, with `label` the handle.
  7. For the health rule, a ticket waits for the owner when it is in the owner's queue, or when one of its open dependencies is. The dependencies are read only for open and in-progress tickets that rank by a goal in focus.
- Instead of: no `--now`, under which no two drafts are equal byte for byte; an empty `text` the writer must fill; counting only the days after the one `since` falls on, which misses decisions; omitting `repository` when there is no remote; a decision target without its handle.
- Topics: status, nxs, json
