# 2026-12-12 · NXS-442 · pm fetches the admissions for its ad-hoc spaces from relayApi.admission with its own bearer

- Decided by: Carsten (2026-12-12, on NXS-442, RFC 0011 open questions 1, 2 and 4 to 7: "Ich stimme den Empfehlungen zu")
- Why: manufakt.io gives a nexus-flow-agent bearer the person's admission, and pm, paired into the person's account, creates its spaces under the person's identity (RFC 0011, "Admissions for pm's ad-hoc spaces").
- Instead of: the person's device creating each role's ad-hoc space, which keeps pm from starting a session of a new role on its own; no ad-hoc spaces on manufakt.io's relay.
- Topics: manufaktio, admission, sessions, spaces
