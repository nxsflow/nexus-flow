---
type: added
facade: changed
---
[en]
A workspace that nexus-flow v2 moved to NoCentralDB with `nxs migrate` now opens read-only in this release, instead of being refused with "written by a newer nxs — upgrade nxs". `nxf`, `nxm` and `nxc` still read its board, its memories and its chat threads, and say on standard error that the workspace moved, into which space, and that `nxs migrate --undo` (run with nxs v2) rolls the move back. Every write is refused with the same explanation, and nothing in `.nxs/` is written: not the database, not its log, not the signing key. `nxs sync` and `nxs init` do not run on a moved workspace and say why.
[de]
Ein Arbeitsbereich, den nexus-flow v2 mit `nxs migrate` nach NoCentralDB umgezogen hat, öffnet in dieser Version schreibgeschützt, statt mit „written by a newer nxs — upgrade nxs“ abgelehnt zu werden. `nxf`, `nxm` und `nxc` lesen sein Board, seine Erinnerungen und seine Chat-Threads weiterhin und sagen auf der Standardfehlerausgabe, dass der Arbeitsbereich umgezogen ist, in welchen Space, und dass `nxs migrate --undo` (mit nxs v2 ausgeführt) den Umzug zurücknimmt. Jeder Schreibvorgang wird mit derselben Erklärung abgelehnt, und in `.nxs/` wird nichts geschrieben: weder die Datenbank noch ihr Log noch der Signaturschlüssel. `nxs sync` und `nxs init` laufen auf einem umgezogenen Arbeitsbereich nicht und sagen, warum.
