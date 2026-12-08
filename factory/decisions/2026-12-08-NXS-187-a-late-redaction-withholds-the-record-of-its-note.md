# 2026-12-08 · NXS-187 · A late redaction withholds the record of its note

- Decided by: coder on NXS-187
- Why: a redaction that reaches the space as a late op comes after its note moved with its text, and the note's `note_add` record holds that text in its payload. The catch-up's change of the redaction empties the note's body, deletes it, and sets the `note_add`'s record to `withheld` with its payload cleared. That is the one change the store lets the move make to an existing record (`Write::withhold_record`); every other change to a record stays refused.
- Instead of: leaving the text in the record, which RFC 0008's "Redacted notes" rules out; or a new record beside the old one, which keeps the text.
- Topics: migration
