# 2026-12-12 · NXS-442 · nxs member list --sessions hints at stale session members, and the person removes them by hand

- Decided by: Carsten (2026-12-12, on NXS-442, RFC 0011 open questions 1, 2 and 4 to 7: "Ich stimme den Empfehlungen zu")
- Why: until NoCentralDB's member expiry (NOC-395), a dead session's member stays; nxs cannot tell whether a session still runs, so the stale hint (ticket_done, replaced) can be wrong and the person looks at each (RFC 0011, "The lifetime of a session member").
- Instead of: nxs member remove --stale; only RFC 0001's nxs member list.
- Topics: members, sessions, cli
