---
type: feature
tickets: [NXS-331]
---
In a terminal, v2's ticket commands print for a person.

## Problem
In a terminal, the ticket commands printed output written for an agent, not for a person.

## Use
`nxs ticket list`, the lanes and `search` print aligned columns (key, type, status, priority, title) with a count by status, `-v` adding assignee, labels and due; `next` prints its three groups with a hint which ticket to claim; `show` prints a page with its fields, texts, relations and notes; and the write commands print one `✓` line, `create` with its branch name. JSON and `--md` print as before.
