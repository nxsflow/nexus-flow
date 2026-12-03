# 2026-12-03 · NXS-182 · The replay reads the run's ops ahead for the notes that end redacted

- Decided by: coder on NXS-182
- Why: RFC 0008 writes one change per op in v1's order, but a note's redaction comes after its `note_add`, and a body once written stays in every member's log. v1's redactions are a grow-only set of tombstones (a `set` of `deleted` on the note, whatever its value), so `FlowReplay::new` takes the run's ops and collects the redacted note ids before the first op. Such a note is created deleted with an empty body in its `note_add`'s change. The records of the `note_add` and of every redaction of it are `withheld` and carry no payload, since the `note_add`'s canonical bytes hold the text. A redaction that arrives as a late op, after its note moved with its text, cannot be withheld by this replay; the catch-up of late ops (NXS-187) decides what it does.
- Instead of: writing the note and deleting it at the redaction, which copies the text into the log; or keeping the redaction's own record with its payload, which holds no text but leaves the note's records split between `withheld` and `applied`.
- Topics: migration, privacy
