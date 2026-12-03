# 2026-12-03 · NXS-308 · `nxs account identity` prints a bare line in both formats

- Decided by: coder on NXS-308, for the owner's review on the PR, since a command name and its output are the owner's
- Why: the identity goes straight into a relay's allowlist secret, and the first watch-bundestag deploy failed on the JSON quotes; a new noun `account` with the verb `identity` follows RFC 0001's `nxs <noun> <verb>`, and a line that is the same with or without `--md` needs no flag to remember. An error stays the error object, so a script still tells a failure from an identity.
- Instead of: JSON `{"account_identity": …}` by default with the bare line behind a flag, which keeps JSON-by-default without exception but asks every operator for the flag; a flag on `nxs member list`, which prints many rows.
- Topics: output, relay, cli
