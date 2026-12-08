# 2026-12-08 · NXS-377 · A late redaction withholds the record of its note, the one write to an existing migration record

- Decided by: Carsten (on NXS-377, 2026-12-08)
- Why: a redaction has to hide the text. When it reaches the space as a late op, its note already moved with its text, and the `note_add`'s migration record holds that text in its `payload`. The move's migration member sets that record's `outcome` from `applied` to `withheld` and clears its `payload`, and changes nothing else; every other write to an existing `migrationRecord` stays refused (RFC 0008, "The migration records", "Redacted notes").
- Instead of: keeping the records strictly append-only with a new record that marks the old one withheld, which leaves the text readable; deleting the old record and writing a withheld one in its place, which leaves a gap in the audit and is a write to the record too.
- Topics: migration
