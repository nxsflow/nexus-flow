# 2026-12-03 · NXS-308 · `nxs account identity` prints JSON, and the bare identity with `--md`

- Decided by: pm, on NXS-308, for the owner's review on the PR, since a new command name is the owner's
- Why: the identity goes straight into a relay's allowlist secret, and the first watch-bundestag deploy failed on the JSON quotes. By default the command prints `{"account_identity": …}`; with `--md` it prints the 64 hex digits and a newline, which is valid Markdown and safe to copy. That keeps RFC 0001's JSON-by-default rule with no exception. A new noun `account` with the verb `identity` follows RFC 0001's `nxs <noun> <verb>`.
- Instead of: the bare line in both formats, an exception to JSON by default; a flag on `nxs member list`, which prints many rows.
- Topics: output, relay, cli
