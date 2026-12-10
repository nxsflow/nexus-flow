---
type: feature
tickets: [NXS-154]
---
`nxs status draft` gathers the facts of the repository's status note from the local copy.

## Problem
Writing a status note meant collecting its facts by hand from several commands.

## Use
`nxs status draft` prints the period (from `--since`, else the end of the newest note no note corrects, else 24 hours), the day in the time zone, the tickets closed and changed in the period, the decisions dated in it, the owner's queue, the flagged tickets, the computed health with the goals it went by, and where the note template is. The same copy, period and options print the same bytes.
