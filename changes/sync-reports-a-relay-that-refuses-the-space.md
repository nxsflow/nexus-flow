---
type: fixed
---
[en]
`nxs sync` no longer reports a sync as done when the relay refused the space, as a relay does that does not allow the space's creator. It fails with the error kind `refused`, naming the space and the relay's code, such as `not_allowed`; the space stays on the device. `nxs sync --status` lists such spaces in a new field, `refused`.
[de]
`nxs sync` meldet eine Synchronisation nicht mehr als fertig, wenn das Relay den Space abgelehnt hat, wie es ein Relay tut, das den Ersteller des Space nicht zulässt. Es schlägt mit der Fehlerart `refused` fehl und nennt den Space und den Code des Relays, etwa `not_allowed`; der Space bleibt auf dem Gerät. `nxs sync --status` führt solche Spaces im neuen Feld `refused` auf.
