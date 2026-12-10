# 2026-12-10 · NXS-378 · A redaction says the text stays in the change history

- Decided by: Carsten, on NXS-378 (2026-12-09), option A, as pm recommended
- Why: a change in the space is signed and cannot be changed, so a redaction that reaches a note after it moved hides its text from every read but cannot erase it from the change history of every member and the relay. Saying so plainly when the redaction runs, and in RFC 0008 ("Secrets and personal data"), promises only what the move can keep; a user rotates a secret the text held.
- Instead of: re-homing the space into a new one without the text, which every member has to rejoin and which needs a space to be deletable (NXS-416, later); writing note text as a personal field, a model change that erases a person's whole share; asking NoCentralDB to erase a single value, which changes its log format.
- Topics: migration, privacy
