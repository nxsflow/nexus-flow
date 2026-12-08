---
type: added
---
[en]
`nxs session end` now ends a session that has a relay of its own. The session leaves every space it is a member of, including its ad-hoc space. `end` then waits until the relay has confirmed the session's writes, and only then deletes the session's database and keys. `--timeout <seconds>` bounds the wait. If the wait times out, `end` is refused with `conflict` and keeps the database and keys; run it again once the relay is reachable. A session that is the last admin of a space it holds is refused with `conflict` and leaves no space. A session without a relay is refused as before while it holds a space or has unconfirmed writes.
[de]
`nxs session end` beendet jetzt eine Session, die ein eigenes Relay hat. Die Session verlässt jeden Space, in dem sie Mitglied ist, auch ihren Ad-hoc-Space. Danach wartet `end`, bis das Relay die Schreibvorgänge der Session bestätigt hat, und löscht erst dann ihre Datenbank und ihre Schlüssel. `--timeout <Sekunden>` begrenzt das Warten. Läuft die Zeit ab, wird `end` mit `conflict` abgelehnt und behält Datenbank und Schlüssel; führe den Befehl erneut aus, sobald das Relay erreichbar ist. Eine Session, die letzte Admin eines Space ist, den sie hält, wird mit `conflict` abgelehnt und verlässt keinen Space. Eine Session ohne Relay wird wie bisher abgelehnt, solange sie einen Space hält oder unbestätigte Schreibvorgänge hat.
