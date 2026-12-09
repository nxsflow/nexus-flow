---
type: feature
tickets: [NXS-366]
facade: changed
---
`nxs ticket history` prints the value each v1 change set, such as the new title.

## Problem
A ticket moved from v1 listed its v1 changes by kind only ("title changed"), without the title, status or note text they set, so the history said little about what had happened to the ticket.

## Use
Run `nxs ticket history <key>`. In `--json`, each v1 op carries `value`: the value it wrote, as a string as v1's `--json` gave the field (`"priority": "1"`), or `null` for an op that writes no value, such as a removal or a cleared field, and for an op whose recorded bytes cannot be read. `--md` appends the value as JSON to the change (`task/item/set/title: "Queue writes"`), and the terminal screen shows it after the change's name, on one line and cut to the width. `Engine::ticket_history` returns the same in `V1Change::value`.
