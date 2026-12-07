# 2026-12-02 · NXS-183 · A moved memory's date and decidedBy are v1's updated and author

- Decided by: coder on NXS-183
- Why: NEX-21's mapping takes "the day of the last write" as `date` and "the author" as `decidedBy`. v1's memory row holds one `author` and one `updated`, which move together with the body register and are what v1 shows as a memory's author and time, so the move takes both from there: the day of `updated`, and `author` as written. The details RFC 0008 leaves to the engine: a memory whose `updated` is no date takes today's, as `nxs decision add` does without `--date`; an empty author becomes "an unnamed v1 author", since `decidedBy` is required; a key with no letter or digit takes `memory` as its topic and slug; and an introduction is cut like a body line, to its first line of at most 200 characters on a word boundary, so a foreign writer's longer one cannot make the decision refused.
- Instead of: the time and author of the memory's last op of any kind, which a later change of category or reading position would move although the memory said nothing new; or refusing the move for a memory without a date or author, which loses it.
- Topics: migration, decisions
