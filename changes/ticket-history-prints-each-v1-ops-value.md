---
type: feature
tickets: [NXS-366]
facade: breaking
---
`nxs ticket history` prints the value each v1 change set, such as the new title.

## Problem
A ticket moved from v1 listed its v1 changes by kind only ("title changed"), without the title, status or note text they set, so the history said little about what had happened to the ticket.

## Use
Run `nxs ticket history <key>`. In `--json`, each v1 op carries `value`: the value it wrote, typed as v1's `--json` gave the field: a string (`"priority": "1"`), or a list field's entry as `{"label", "value"}`, or `null` for an op that writes no value, such as a removal or a cleared field, and for an op whose recorded bytes cannot be read. `--md` names the op and field and gives the value as JSON (`set title: "Queue writes"`, `set note.deleted: "1"`), and the terminal screen shows it after the change's name, on one line and cut to the width. `Engine::ticket_history` returns the same in `V1Change::value`, a `V1Value`. `V1Change` gains that public field, so code that builds a `V1Change` as a struct literal has to set it.
