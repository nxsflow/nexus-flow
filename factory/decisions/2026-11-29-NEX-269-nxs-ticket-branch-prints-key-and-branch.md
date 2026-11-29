# 2026-11-29 · NEX-269 · `nxs ticket branch` prints `{key, branch}`

- Decided by: Carsten
- Why: RFC 0002 did not name `branch`'s JSON, and v1 had no such command. It prints a record, `{key, branch}`, like the other ticket commands, so a field added later does not break a reader; `--md` prints the bare name. #275 first shipped a single JSON string; NEX-270 changes it. RFC 0002, "Commands, JSON and the seam", says so.
- Instead of: (b) a single JSON string.
- Topics: tickets, json, cli, v2
