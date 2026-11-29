---
type: added
---
[en]
`nxs ticket next`, `ready`, `blocked`, `deferred`, `closed`, `archived` and `recap` are v1's lanes, with v1's flags. `next` shows the work to take up now: the claimed tickets that can close, each started epic with its open children, then the ready rest, each in the order of status, priority, type, due date and key; `--now`, `--type`, `--in`, `--label`, `--sort`, `--limit`, `--paginate` and `--token` work as for `list`. `ready`, `blocked` and `deferred` show the open tickets of each state, `closed` and `archived` the newest first, and `recap` the ten newest closes, archived ones included, or `--limit` of them from `--since` on.
[de]
`nxs ticket next`, `ready`, `blocked`, `deferred`, `closed`, `archived` und `recap` sind die Lanes aus v1, mit den Flags aus v1. `next` zeigt die Arbeit, die jetzt dran ist: die übernommenen Tickets, die sich schließen lassen, jedes begonnene Epic mit seinen offenen Kindern, dann die übrigen bereiten Tickets, jeweils nach Status, Priorität, Typ, Fälligkeit und Schlüssel geordnet; `--now`, `--type`, `--in`, `--label`, `--sort`, `--limit`, `--paginate` und `--token` wirken wie bei `list`. `ready`, `blocked` und `deferred` zeigen die offenen Tickets jedes Zustands, `closed` und `archived` die neuesten zuerst, und `recap` die zehn zuletzt geschlossenen, archivierte eingeschlossen, oder `--limit` davon ab `--since`.
