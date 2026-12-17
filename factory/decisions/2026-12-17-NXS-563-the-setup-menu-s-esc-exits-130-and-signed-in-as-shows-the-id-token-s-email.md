# 2026-12-17 · NXS-563 · The setup menu's Esc exits 130, and "Signed in as" shows the ID token's email

- Decided by: coder on NXS-563
- Why: RFC 0012 has Esc end the setup "as Ctrl-C does: nothing is written and no JSON is printed", and a shell reads a run ended by Ctrl-C as exit 130, so `nxs sync` exits 130 with empty stdout and stderr rather than with a new error kind. The RFC leaves open where `<account>` comes from: the broker's ID token carries the `email` the `openid email` scopes ask for, and `nxs` shows it without checking its signature, since it only names the account to the person and decides nothing; without one the line reads "Signed in to manufakt.io".
- Instead of: a `cancelled` error kind in the JSON contract, which the RFC rules out by printing no JSON; asking the backend for a display name, a call RFC 0012 does not name.
- Topics: sync, cli, manufaktio
