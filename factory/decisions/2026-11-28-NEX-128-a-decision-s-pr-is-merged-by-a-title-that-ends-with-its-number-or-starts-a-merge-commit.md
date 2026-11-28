# 2026-11-28 · NEX-128 · A decision's PR is merged by a title that ends with its number or starts a merge commit

- Decided by: coder on NEX-128
- Why: RFC 0003, "Derived state", reads a commit's title for `(#<n>)` at its end or `Merge pull request #<n>` at its start, without saying what counts as the end or where the number stops. The title is git's subject (`%s`) with trailing whitespace left out; it counts when it ends with `(#` and digits and `)`, as GitHub's squash writes it, or starts with `Merge pull request #` and digits, as a merge commit writes it, whatever follows them. The digits are read whole, so `#150` and `(#151)` are not `#15`. `(#14)` anywhere else in the title, as in `Fix (#14) and more`, does not count. `<n>` is the last path segment of the `pr` URL when it is all digits, as for a ticket's PR (NEX-118); a URL without one skips the rule. Unlike a ticket's PR, the title need not name a key.
- Instead of: reading `(#n)` anywhere in the title, as the ticket's PR rule does, which the RFC does not say and which counts a title that only mentions the PR.
- Topics: decisions, git, derived-state, v2
