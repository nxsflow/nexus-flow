---
type: added
---
[en]
`nxs request watch` prints the repository's open and accepted requests, then one JSON line per change to its requests, their threads and the requests its tickets link, as the change reaches the local copy: `{change, origin, request, entry}`. With `--once` it exits with status 0 after the first change another member made, so a framework that wakes a session when a background command exits wakes it on a new request. `Engine::request_watch` gives the same events to the library.
[de]
`nxs request watch` gibt die offenen und angenommenen Requests des Repositorys aus und danach eine JSON-Zeile pro Änderung an seinen Requests, ihren Threads und den Requests, auf die seine Tickets verweisen, sobald die Änderung die lokale Kopie erreicht: `{change, origin, request, entry}`. Mit `--once` endet der Befehl mit Status 0 nach der ersten Änderung eines anderen Mitglieds, sodass ein Framework, das eine Session weckt, wenn ein Hintergrundbefehl endet, sie bei einem neuen Request weckt. `Engine::request_watch` liefert der Bibliothek dieselben Ereignisse.
