# 2026-11-29 · NEX-209 · `edited` and `conflict` are `null` until NoCentralDB can inspect a space

- Decided by: Carsten
- Why: RFCs 0003, 0005, 0007 and 0009 put `edited` or `conflict` keys in their JSON, but NoCentralDB 0.1 has no `space.inspect`, so field conflicts and edits cannot be detected yet; only deleted objects can. Until it can, each such key is `null`, so readers never see a confident `false`; the key keeps its place, and NEX-203 fills it. RFC 0001, "What it does not do", says so.
- Instead of: (b) showing `false`, which can claim "not edited" about an edited record; (c) leaving the key out, which changes the JSON's shape later.
- Topics: json, nocentraldb, decisions, goals, status, requests, v2
