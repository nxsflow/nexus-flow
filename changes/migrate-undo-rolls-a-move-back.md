---
type: added
---
[en]
The move from v1 can be rolled back (RFC 0008, "Rolling back"): the undo restores the v1 workspace's database header and removes its marker, so v1 opens and writes the workspace again; it sets the run `undone`, deletes the run's tickets with their notes, work links and references, late ones from other devices included, and writes one decision that supersedes every decision the run wrote. The migration records stay. Its report lists the deleted tickets another member changed. The `nxs migrate --undo` flag that calls it comes with NXS-189.
[de]
Der Umzug aus v1 lässt sich zurücknehmen (RFC 0008, „Rolling back“): Das Rückgängigmachen stellt den Datenbank-Header des v1-Workspace wieder her und entfernt seine Markierung, sodass v1 den Workspace wieder öffnet und beschreibt; es setzt den Lauf auf `undone`, löscht die Tickets des Laufs mit ihren Notizen, Arbeitslinks und Referenzen, auch die verspätet von anderen Geräten nachgeholten, und schreibt eine Entscheidung, die jede Entscheidung des Laufs ablöst. Die Migrationsdatensätze bleiben erhalten. Der Bericht nennt die gelöschten Tickets, die ein anderes Mitglied geändert hat. Das Flag `nxs migrate --undo`, das es aufruft, kommt mit NXS-189.
