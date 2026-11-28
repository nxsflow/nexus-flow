# 2026-11-28 · NEX-111 · A lone - reads the fields to set as one JSON object keyed by --set's names

- Decided by: coder on NEX-111
- Why: RFC 0002 lists a trailing `[-]` for `update`, as v1's `update -` read the fields to set as one JSON object from stdin. The object's keys are the names `--set` takes, and are checked as `--set` checks them; a text is the value, `null` clears the field as an empty value does, and a number or boolean is its JSON text, so `"priority": 3` works. The relation flags may stand beside `-`; `--set` may not, so one field never comes from two sources, and any other argument than `-` is `validation`.
- Instead of: a payload that also carries the relations, which v1's did not; or allowing `--set` beside it, which would make the winner of a field set in both an ordering rule.
- Topics: tickets, nxs, v2
