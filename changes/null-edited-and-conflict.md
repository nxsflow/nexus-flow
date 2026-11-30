---
type: changed
---
[en]
The goal commands print `conflict: null` and the decision commands `edited: null` instead of `false`: nexus-flow cannot detect concurrent writes or edits until NoCentralDB can inspect a space, so it no longer claims there were none.
[de]
Die Ziel-Befehle geben `conflict: null` und die Entscheidungs-Befehle `edited: null` statt `false` aus: nexus-flow kann gleichzeitige Schreibvorgänge und Änderungen erst erkennen, wenn NoCentralDB einen Raum prüfen kann, und behauptet daher nicht mehr, es habe keine gegeben.
