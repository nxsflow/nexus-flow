---
type: fixed
facade: none
---
[en]
`nxs sync` no longer times out with changes counted as unconfirmed that the relay has already confirmed. This happened when another command still had the same database open and its push was answered while `nxs sync` opened it. `nxs sync` now opens the database again once it has stayed connected with nothing behind and the same changes unconfirmed for two seconds, and then finishes.
[de]
`nxs sync` bricht nicht mehr mit einer Zeitüberschreitung ab, weil es Änderungen als unbestätigt zählt, die das Relay schon bestätigt hat. Das geschah, wenn ein anderer Befehl dieselbe Datenbank noch offen hatte und dessen Push beantwortet wurde, während `nxs sync` sie öffnete. `nxs sync` öffnet die Datenbank jetzt erneut, sobald sie zwei Sekunden lang verbunden war, nichts aussteht und dieselben Änderungen unbestätigt blieben, und schließt dann ab.
