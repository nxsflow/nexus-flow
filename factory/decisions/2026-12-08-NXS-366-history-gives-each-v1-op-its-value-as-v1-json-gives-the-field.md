# `nxs ticket history` gives each v1 op its value, as v1's `--json` gives the field

- Date: 2026-12-08
- Ticket: NXS-366
- Decided by: pm, within the owner's answer to NXS-304 (Q2 (a): the values come in a follow-up)

## Decision

Every op in `history`'s `v1` list carries `value`. It is the value the op wrote, decoded from v1's op bytes, in the form v1's `--json` gives that field: a string, a number, a boolean, a list or an object. An op that writes no value, such as a removal, has `value: null`. `history --md` prints each op on one line with its op, field and the value as JSON, for example `set title: "Queue writes"`.

## Why

An agent reads the value with the same type v1's records gave it, so nothing in the shape is new. A `null` keeps the record's keys the same for every op.

## Not taken

- The value as raw bytes or base64. Nobody can read that.
- The value only in `--md`. That would break CLI and library parity.
