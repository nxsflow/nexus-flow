# 2026-12-08 · NXS-366 · History gives each v1 op its value as v1 json gives the field

- Decided by: pm, within the owner's answer to NXS-304 (Q2 (a): the values come in a follow-up)
- Why: each op in `nxs ticket history`'s `v1` list carries `value`, decoded from v1's op bytes and typed as v1's `--json` types that field, or `null` for an op that writes no value; `--md` prints op, field and value as JSON (`set title: "Queue writes"`). An agent reads the type it knows, and every op keeps the same keys. Written into RFC 0002.
- Instead of: raw bytes or base64; the value in `--md` only, which breaks CLI and library parity.
- Topics: tickets, history, migration, json
