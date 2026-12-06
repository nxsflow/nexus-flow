---
type: added
---
[en]
v2's `nxs prime` now starts with how to use `nxs`: a short fixed text for each of the modules nxs, goals, tickets and decisions, in that order, with the few commands a session needs and the rules `--help` does not teach. JSON starts with `usage`, a list of `{module, text}`; Markdown and the screen start with "Using nxs", one section per module. The texts are built into `nxs`, so every session of one version reads the same lines, with or without a role block and before the first sync. The library gains `Engine::usage()`, which returns the same texts without opening a database.
[de]
`nxs prime` in v2 beginnt jetzt damit, wie man `nxs` benutzt: ein kurzer fester Text für jedes der Module nxs, goals, tickets und decisions, in dieser Reihenfolge, mit den wenigen Befehlen, die eine Sitzung braucht, und den Regeln, die `--help` nicht lehrt. JSON beginnt mit `usage`, einer Liste von `{module, text}`; Markdown und der Bildschirm beginnen mit „Using nxs“, einem Abschnitt pro Modul. Die Texte sind in `nxs` eingebaut, sodass jede Sitzung einer Version dieselben Zeilen liest, mit oder ohne Rollenblock und vor der ersten Synchronisierung. Die Bibliothek erhält `Engine::usage()`, das dieselben Texte liefert, ohne eine Datenbank zu öffnen.
