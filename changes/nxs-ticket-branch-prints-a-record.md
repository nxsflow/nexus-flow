---
type: changed
---
[en]
`nxs ticket branch <key>` prints a record in JSON, `{"key": "ka.42", "branch": "ka.42-tickets-in-nocentraldb"}`, in place of the name as one JSON string. `key` is the key as the other ticket commands show it. `--md` still prints the name alone, so `git switch -c "$(nxs --md ticket branch ka.42)"` works as before.
[de]
`nxs ticket branch <key>` gibt in JSON einen Datensatz aus, `{"key": "ka.42", "branch": "ka.42-tickets-in-nocentraldb"}`, statt des Namens als einen JSON-String. `key` ist der Schlüssel, wie ihn die anderen Ticket-Befehle zeigen. `--md` gibt weiterhin den Namen allein aus, sodass `git switch -c "$(nxs --md ticket branch ka.42)"` wie bisher funktioniert.
