# 2026-11-29 · NEX-101 · nxs session start takes --role pm and --pairing only together

- Decided by: coder on NEX-101
- Why: RFC 0001 writes the flags as one optional group, `nxs session start [--role pm --pairing]`, and only pm is paired into an account; every other role session is pm's sub-agent and starts without flags. Either flag alone, or `--role` with any role but `pm`, is refused with `validation` before a session folder is created. A wrong or garbled response to `nxs session complete-pairing` is `validation`; a role session, or a pm paired already, is `conflict`.
- Instead of: `--role <role>` on every session start, which would carry a role RFC 0001 gives to `nxs member add`, not to the session.
- Topics: sessions, cli, v2
