---
type: fix
tickets: [NEX-273]
introduced: cycle
---
`nxs ticket work` records when it set a PR's state, and `pr_closed_unmerged` now flags a ticket whose PR was closed without merge after the ticket closed.

## Symptom
A ticket was not flagged `pr_closed_unmerged` although a PR linked to it was closed without merge.

## When
The PR was linked before the ticket closed and recorded closed without merge later, while other work kept the ticket closed.

## Cause
`pr_closed_unmerged` judged a PR by when it was linked, since a work link did not record when its state was set.

## Fix
`nxs ticket work` records when it set a PR's state, and `pr_closed_unmerged` compares that time with the ticket's close. A PR linked before this release is judged by when it was linked, as before.
