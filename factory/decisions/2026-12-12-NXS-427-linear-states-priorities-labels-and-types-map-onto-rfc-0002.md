# 2026-12-12 · NXS-427 · Linear's states, priorities, labels and relations map onto RFC 0002 as pm decided

- Decided by: pm
- Why: RFC 0002 has three statuses, five priorities, six types and no project collection, and Linear's team NXS uses six states, four priorities and six labels. The mapping keeps what the factory reads:
  - Backlog, Todo and Triage become `open`, In Progress becomes `in_progress`, Done becomes `closed`/`done`, Canceled becomes `closed`/`canceled` with "Canceled in Linear.", and Duplicate becomes `closed`/`replaced` with `replacedBy` from its duplicate relation. A duplicate without its target is canceled and reported.
  - Urgent, High, Medium and Low become P0 to P3. No priority stays unset.
  - A ticket with children becomes `epic`, `needs-owner` becomes `question`, `rfc` becomes `decision`, Bug becomes `bug`, Feature becomes `feature`, and every other ticket becomes `chore`. "Owner:" titles get no special case: the report lists them as `owner_title`, so the owner can retype one by hand.
  - Labels stay verbatim, and a project becomes a label of its name in lower case (`migrate-to-nocentraldb`).
  - Linear's parent becomes `parent`. A blocks B becomes B's `dependsOn` A, related and similar become `mentions`, and `NXS-n` or `NEX-n` in a description or comment becomes a mention of that imported ticket.
- Instead of: Urgent to Low as P1 to P4, Linear's own numbers, which leaves P0 unused; a special case for "Owner:" titles; and dropping the project.
- Topics: tickets, migration, linear
