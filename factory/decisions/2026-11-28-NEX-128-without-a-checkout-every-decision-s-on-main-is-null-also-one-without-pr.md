# 2026-11-28 · NEX-128 · Without a checkout every decision's on main is null, also one without pr

- Decided by: coder on NEX-128
- Why: RFC 0003 says "on main" is `null`, not known, for a caller without a checkout, and that a decision without `pr` is on main once it is made. A caller without a checkout reads "on main" as not known for every ticket, an artifact's included (NEX-118), so a decision reads the same: `null` for every decision, with or without `pr`. With a checkout git cannot read, what needs no git is still known: a decision without `pr` is on main, and one with `pr` is on main when its triggering ticket is; otherwise it is `null`, since its PR's commit cannot be looked for. In force and superseded by need no git and are always known.
- Instead of: `true` for a decision without `pr` also without a checkout, which would make "on main" known for decisions but not for artifacts.
- Topics: decisions, derived-state, v2
