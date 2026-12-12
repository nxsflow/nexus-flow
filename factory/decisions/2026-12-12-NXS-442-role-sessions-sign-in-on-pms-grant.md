# 2026-12-12 · NXS-442 · Role sessions sign in to manufakt.io on pm's grant, and the person confirms once per pm

- Decided by: Carsten (2026-12-12, on NXS-442, RFC 0011 open question 3: "die zweite Option; genau hier würden die adhoc Spaces eine Rolle spielen, sobald diese Funktion von NoCentralDB bereitgestellt wird")
- Why: a person who confirms a device code for every role session, and again every 12 hours, becomes the bottleneck of the lanes, and RFC 0001 already has the person act once per pm. pm passes its grant on, and a role session's sign-in ends and is revoked with pm's. It depends on central-infra's broker letting a pm's grant mint session tokens (CEN-75, not decided yet; central-infra proposes an RFC 8693 token exchange, and nexus-flow asks that the tokens reach the session from the broker directly). Until it ships, role sessions do not sync through manufakt.io's relay. Ad-hoc spaces will play a part here once NoCentralDB provides that function; RFC 0011 designs nothing on top of them.
- Instead of: one device code per role session, confirmed by the person; role sessions kept off manufakt.io's relay.
- Topics: manufaktio, auth, sessions
