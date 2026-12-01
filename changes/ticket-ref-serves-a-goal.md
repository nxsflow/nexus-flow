---
type: added
---
[en]
`nxs ticket ref <key> --serves <goal>` names a goal of the coordination space that the ticket serves, by the goal's key or object id, and labels the reference with the goal's key and title. A second `--serves` to the same goal fails with `goal_already_served`. Each reference to a goal in a ticket's `references` now shows `goal_status`, the goal's status or `null` for a reader who cannot resolve it, and `current`, whether the goal belongs to the coordination space `nexus-flow.toml` names.
[de]
`nxs ticket ref <key> --serves <goal>` nennt ein Ziel des Koordinationsraums, dem das Ticket dient, über den Schlüssel oder die Objekt-ID des Ziels, und beschriftet die Referenz mit Schlüssel und Titel des Ziels. Ein zweites `--serves` auf dasselbe Ziel scheitert mit `goal_already_served`. Jede Referenz auf ein Ziel in den `references` eines Tickets zeigt jetzt `goal_status`, den Status des Ziels oder `null` für einen Leser, der es nicht auflösen kann, und `current`, ob das Ziel zu dem Koordinationsraum gehört, den `nexus-flow.toml` nennt.
