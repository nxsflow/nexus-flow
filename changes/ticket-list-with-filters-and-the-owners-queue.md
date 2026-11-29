---
type: added
---
[en]
`nxs ticket list` lists the unarchived tickets in key order, or in the order of `next` with `--sort rank`, narrowed by `--status`, `--type` (repeatable), `--in <epic>`, `--label`, `--assignee` and `--owner`, the owner's queue of open questions and of open tickets the owner's account holds. `--limit` cuts the list and says how long it is; `--paginate` hands out a token for the next page, which `--token` passes back. Each ticket carries its derived state, as `show` gives it.
[de]
`nxs ticket list` listet die nicht archivierten Tickets in Schlüsselreihenfolge, oder mit `--sort rank` in der Reihenfolge von `next`, eingegrenzt durch `--status`, `--type` (wiederholbar), `--in <Epic>`, `--label`, `--assignee` und `--owner`, die Warteschlange des Owners aus offenen Fragen und offenen Tickets, die das Konto des Owners hält. `--limit` kürzt die Liste und nennt ihre Länge; `--paginate` gibt ein Token für die nächste Seite aus, das `--token` zurückgibt. Jedes Ticket trägt seinen abgeleiteten Zustand, wie `show` ihn liefert.
