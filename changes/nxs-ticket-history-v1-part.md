---
type: added
---
[en]
`nxs ticket history <key>` prints a ticket's history. A ticket moved from v1 lists every v1 op from its migration records, oldest first, each with its v1 author, time, kind of change and what the move did with it. JSON prints `{key, id, v1_id, v1, waits_for}`; `v1` is `null` for a ticket made in v2, and `waits_for` is `"R6"`: the changes made in v2 are listed once NoCentralDB says who signed a change. `--md` prints one line per op. `Engine::ticket_history` returns the same.
[de]
`nxs ticket history <key>` gibt die Historie eines Tickets aus. Ein aus v1 umgezogenes Ticket listet jede v1-Operation aus seinen Migrationsdatensätzen auf, die älteste zuerst, jeweils mit v1-Autor, Zeitpunkt, Art der Änderung und dem, was der Umzug mit ihr gemacht hat. JSON gibt `{key, id, v1_id, v1, waits_for}` aus; `v1` ist `null` für ein in v2 angelegtes Ticket, und `waits_for` ist `"R6"`: Die in v2 gemachten Änderungen werden aufgelistet, sobald NoCentralDB sagt, wer eine Änderung signiert hat. `--md` gibt eine Zeile pro Operation aus. `Engine::ticket_history` liefert dasselbe.
