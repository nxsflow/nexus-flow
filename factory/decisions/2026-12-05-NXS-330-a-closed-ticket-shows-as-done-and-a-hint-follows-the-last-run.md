# 2026-12-05 · NXS-330 · The status helper shows `closed` as `✓ done`, and an error's hint is the text after its last `; run `

- Decided by: coder on NXS-330
- Why: the design names the sign `✓ done`, and a ticket's status is `closed` in the store, so the helper maps `closed` to it; an unknown status prints as it is. The design splits an error message into the failure and the hint only where it has the form "…; run X"; splitting at the last `; run ` keeps a failure that holds a semicolon of its own whole
- Instead of: a sign `✓ closed` the design does not show, or splitting at the first `; run `
- Topics: cli-output, nxs
