# 2026-11-28 · NEX-251 · A ticket's relation fields are lists of keys

- Decided by: Carsten
- Why: RFC 0002 named a ticket's relation fields (`children`, `contributes_to`, `mentions`, `mentioned_by`, `replaces`) but not their shape, and did not lay out `nxs ticket show --md`; agents read both. Each relation field is a list of ticket keys, sorted by key, and `show --md` prints a title line with the key and status, then the fields as a list, then the body and the notes, as #247 built it. Keys are stable and cheap, one shape serves every relation, and titles or status can be added later as an additive change. RFC 0002, "Commands, JSON and the seam", says so.
- Instead of: (b) a list of objects `{key, title, status}` per relation, which makes `show` read every related ticket and grows the JSON with every relation.
- Topics: tickets, output, v2
