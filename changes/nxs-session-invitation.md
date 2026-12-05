---
type: added
---
[en]
`nxs session invitation` prints the invitation of the session `NXS_SESSION` names again, in the shape `nxs session start` and `nxs session complete-pairing` printed it (`session`, `member`, `invitation`), so a lost output no longer means pairing pm all over again. It works for a role session and for a paired pm; a pm still waiting to be paired is refused with `conflict` and told to run `nxs session complete-pairing` first. `Engine::session_invitation` does the same through the library.
[de]
`nxs session invitation` gibt die Einladung der Sitzung, die `NXS_SESSION` nennt, erneut aus, in der Form, in der `nxs session start` und `nxs session complete-pairing` sie ausgegeben haben (`session`, `member`, `invitation`), sodass eine verlorene Ausgabe nicht mehr bedeutet, pm ganz neu zu koppeln. Es funktioniert für eine Rollensitzung und für ein gekoppeltes pm; ein pm, das noch auf die Kopplung wartet, wird mit `conflict` abgelehnt und aufgefordert, zuerst `nxs session complete-pairing` auszuführen. `Engine::session_invitation` tut dasselbe über die Bibliothek.
