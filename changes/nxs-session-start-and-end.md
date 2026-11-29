---
type: added
---
[en]
`nxs session start` starts a role session's member as a sub-agent, with its database and key file under `sessions/<session id>/` in the data directory, and prints `session`, `member` and `invitation`: the invitation pm adds with `nxs member add`, which holds nothing secret. `member` is `null` until the member's id can be known before pm adds it. `nxs session end` ends the session `NXS_SESSION` names and deletes its database and keys; while the member has unconfirmed writes or still holds a space, it refuses and deletes nothing. `Engine::session_start` and `Engine::session_end` do the same through the library.
[de]
`nxs session start` startet das Mitglied einer Rollensitzung als Sub-Agent, mit seiner Datenbank und Schlüsseldatei unter `sessions/<Sitzungs-ID>/` im Datenverzeichnis, und gibt `session`, `member` und `invitation` aus: die Einladung, die pm mit `nxs member add` hinzufügt und die nichts Geheimes enthält. `member` ist `null`, bis sich die ID des Mitglieds kennen lässt, bevor pm es hinzufügt. `nxs session end` beendet die Sitzung, die `NXS_SESSION` nennt, und löscht ihre Datenbank und Schlüssel; solange das Mitglied unbestätigte Schreibvorgänge hat oder noch einen Space hält, verweigert es und löscht nichts. `Engine::session_start` und `Engine::session_end` tun dasselbe über die Bibliothek.
