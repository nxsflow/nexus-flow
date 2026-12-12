# 2026-12-12 · NXS-442 · A session signs in with a device code in two steps, nxs sign-in --device and --wait

- Decided by: Carsten (2026-12-12, on NXS-442, RFC 0011 open questions 1, 2 and 4 to 7: "Ich stimme den Empfehlungen zu")
- Why: an agent's tool shows a command's output only when it ends, and the person must see the code while the wait runs; it matches nxs device join --request and --answer (RFC 0011, "Signing in with a device code").
- Instead of: one command that prints JSON lines, the code first and the result last.
- Topics: manufaktio, auth, sessions, cli
