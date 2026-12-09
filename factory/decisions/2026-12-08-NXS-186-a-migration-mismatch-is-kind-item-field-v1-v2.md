# 2026-12-08 · NXS-186 · A migration mismatch is `{kind, item, field, v1, v2}`

- Decided by: pm
- Why: RFC 0008, "Verifying", says each mismatch lists the v1 value and the space's value, but gave no JSON shape. One shape serves every kind (`ticket`, `note`, `memory`, `decision_file`, `closed`, `record`); `item` names the v1 id, memory key, path or op id; `v1` and `v2` match the names `late_conflict` already uses in the report; `null` marks a side with no value. The run stores them in its `report`, so a later run can refuse with `verification_failed` and list them. Written into RFC 0008, "What the move reports".
- Instead of: `space` for the second value; a separate shape per kind.
- Topics: migration, verify, json
