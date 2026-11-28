# 2026-11-28 · NEX-113 · --replaced-by goes only with --as replaced, and names another ticket of the space

- Decided by: coder on NEX-113
- Why: RFC 0002 says `replaced` requires `--replaced-by`, but not what `--replaced-by` does beside `done` or `canceled`. Since `replacedBy` holds "the ticket that carries the work on" only for `replaced`, a replacement beside another resolution is `validation`, not stored; a ticket named as its own replacement is `validation`, and a key the space does not hold is `key_not_found`. The checks run in this order: the reason, the resolution and its replacement flag, a ticket that is closed already, the replacement's key (`close_needs_replacement` when it is missing), and last the work a `done` needs (`close_needs_work`). `show` prints `replaced_by` as the replacement's key, and `show --md` adds `- Replaced by:` after `- Resolution:`.
- Instead of: ignoring `--replaced-by` beside `done` or `canceled`, which would drop what the writer gave silently; or storing it, which would make `replacedBy` name a ticket that does not carry the work on.
- Topics: tickets, nxs, v2
