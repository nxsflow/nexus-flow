# 2026-11-29 · NEX-129 · nxs decision add prints the derived on main

- Decided by: coder on NEX-129, on pm's request
- Why: NEX-128 derives "on main" from the local git, so the provisional `null` of NEX-127 for a new decision with `pr` is no longer needed. `decisions::add` reads what is derived for the decision it just wrote, as `nxs decision show` reads it, so `add` and `show` print the same `in_force`, `superseded_by` and `on_main`: `true` when its pull request's commit is already on the base branch, `false` when it is not, and `null` only where git cannot answer.
- Instead of: keeping `null` for every new decision with `pr`, which is wrong for a decision recorded after its PR merged.
- Topics: decisions, derived-state, nxs, v2
- Supersedes: 2026-11-27-NEX-127-a-new-decision-with-a-pr-prints-on-main-null-until-its-derivation-lands.md
