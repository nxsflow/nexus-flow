# 2026-12-12 · NXS-457 · A session without a role record is named by its kind on the broker's page

- Decided by: coder on NXS-457
- Why: RFC 0011 takes the role and ticket of `session_name` (`nxs session <role>[ <ticket>] on <host>`) from the session's role record, but pm signs in before it is paired and added, so it has none. A session without a readable record is named `pm` when it is pm's session (the `agent` mark), and with no role otherwise (`nxs session on <host>`); the ticket is the record's ticket key. The host is `HOSTNAME`, else the kernel's host name, else `hostname`.
- Instead of: refusing the sign-in until a record exists, which would keep pm from ever signing in before its pairing.
- Topics: manufaktio, sessions
