---
type: added
---
[en]
The library offers `Engine::subscribe`: a stream of changes to the whole local database, for a view that redraws. It yields one `Change { space, origin }` per fold, naming the space that changed and whether it was this member's own write (`Origin::Local`) or one that sync brought (`Origin::Remote`); writes that arrive before the stream is read again come as one change. It never makes a network request.
[de]
Die Bibliothek bietet `Engine::subscribe`: einen Strom der Änderungen an der gesamten lokalen Datenbank, für eine Ansicht, die sich neu zeichnet. Er liefert je Faltung eine `Change { space, origin }`, die den geänderten Space nennt und angibt, ob es ein eigener Schreibvorgang dieses Mitglieds war (`Origin::Local`) oder einer, den die Synchronisation gebracht hat (`Origin::Remote`); Schreibvorgänge, die eintreffen, bevor der Strom wieder gelesen wird, kommen als eine Änderung. Er stellt nie eine Netzwerkanfrage.
