# 2026-12-12 · NXS-448 · nxs member requests is one command that lists anywhere and answers only in a terminal

- Decided by: pm (the merged shape with RFC 0011, NXS-442, and the one output of an answer, on coder on NXS-448's proposal)
- Why: RFC 0011 and RFC 0001 each defined `nxs member requests`, and it must be one command: `nxs member requests [--watch] [--decline]` lists anywhere, as a JSON array without a terminal or with `--json`; accepting and declining need a terminal and refuse with `terminal_required` otherwise. It answers a device's request and a session's alike, and an answer prints RFC 0011's `{member, kind, fingerprint, state}`, `state` `paired` or `declined`, for both kinds. RFC 0011's "The person accepts" is rewritten to the same shape in #482.
- Instead of: two commands; RFC 0011's `validation` without a terminal; the shape of `nxs device pair --through-relay` for an accepted device request.
- Topics: pairing, cli, json, errors
- Supersedes: 2026-12-12-NXS-448-nxs-member-requests-accepts-only-interactively-and-never-shows-the-words.md
