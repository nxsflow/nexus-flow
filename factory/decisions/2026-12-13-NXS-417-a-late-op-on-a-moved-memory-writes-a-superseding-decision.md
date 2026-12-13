# 2026-12-13 · NXS-417 · A late op on a moved memory writes a superseding decision

- Decided by: owner
- Why: a moved memory is a decision, and decisions are append-only (RFC 0003), so a late v1 op cannot change it in place. A late op is an edit the person meant to keep, and superseding is how RFC 0003 says "this text replaces that one": the late op's text becomes a decision that supersedes the moved one, written by the migration member with the v1 op id in its migration record, and a late `forget` withdraws the decision. RFC 0008, "Several devices".
- Instead of: a new, unrelated decision, which leaves two contradicting decisions with nothing saying which holds; or keeping the op `dropped` and reporting it, which loses the late text unless someone acts on the report.
- Topics: migration, decisions
