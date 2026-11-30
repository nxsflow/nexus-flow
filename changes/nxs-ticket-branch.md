---
type: added
---
[en]
`nxs ticket branch <key>` prints a ticket's branch name: its key, a hyphen, and a slug of its title of at most 40 characters, cut on a word boundary, such as `ka.42-tickets-in-nocentraldb`. Latin letters with marks are folded to ASCII (`ö` to `o`, `ß` to `ss`); other letters outside ASCII are left out. JSON prints a record, `{"key": "ka.42", "branch": "ka.42-tickets-in-nocentraldb"}`, with the key as the other ticket commands show it; `--md` prints the name alone, so `git switch -c "$(nxs --md ticket branch ka.42)"` works.
[de]
`nxs ticket branch <key>` gibt den Branch-Namen eines Tickets aus: seinen Schlüssel, einen Bindestrich und einen Slug seines Titels mit höchstens 40 Zeichen, an einer Wortgrenze gekürzt, etwa `ka.42-tickets-in-nocentraldb`. Lateinische Buchstaben mit Zeichen werden nach ASCII gefaltet (`ö` zu `o`, `ß` zu `ss`); andere Buchstaben außerhalb von ASCII entfallen. JSON gibt einen Datensatz aus, `{"key": "ka.42", "branch": "ka.42-tickets-in-nocentraldb"}`, mit dem Schlüssel, wie ihn die anderen Ticket-Befehle zeigen; `--md` gibt den Namen allein aus, sodass `git switch -c "$(nxs --md ticket branch ka.42)"` funktioniert.
