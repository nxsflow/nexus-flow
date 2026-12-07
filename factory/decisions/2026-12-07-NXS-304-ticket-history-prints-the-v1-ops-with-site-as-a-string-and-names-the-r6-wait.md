# 2026-12-07 · NXS-304 · `nxs ticket history` prints the v1 ops, with `site` as a string, and names the R6 wait

- Decided by: Carsten
- Why: `history` prints `{key, id, v1_id, v1, waits_for}`, each v1 op as `{position, origin, kind, author, wall_clock, lamport, site, outcome}`. One record serves a moved ticket and one made in v2; `null` for `v1_id` and `v1` tells "made in v2" from "moved with no ops"; v1's site is wider than a JavaScript number holds exactly, so it is a string; `waits_for: "R6"` says why the v2 changes are not listed yet. Values are left out for now (NXS-366), and a screen for people follows (NXS-367). Written into RFC 0002, "Commands, JSON and the seam".
- Instead of: `site` as a number; `[]` for a ticket made in v2; leaving the R6 wait unsaid.
- Topics: tickets, history, migration, json
