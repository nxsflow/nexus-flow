# 2026-11-30 · NEX-146 · nxs goal edit unsets a blank field and refuses an empty edit

- Decided by: coder on NEX-146
- Why: RFC 0005 names `nxs goal edit`'s flags but not how a field is unset. A blank `--description`, `--reached-when` or `--owner` unsets it, as `nxs goal add` leaves a blank one unset; a blank title is refused, since every goal has one. An edit with no field and no place, a place given to `nxs goal status` for a status other than `focus`, and a goal placed before or after itself are refused with `validation` and write nothing.
- Instead of: a flag of its own per field to unset it, such as `--no-owner`, which the RFC does not name.
- Topics: goals, cli, v2
