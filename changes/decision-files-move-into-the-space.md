---
type: added
---
[en]
The move from v1 carries a repository's `factory/decisions/` into its space: each file merged on the base branch becomes one decision, older first, with its topics, tickets and supersessions, and a second run moves only the files merged since. A `Supersedes:` line that names a file the folder does not hold stays in the decision's text and is reported as `unresolved_supersedes`.
[de]
Der Umzug von v1 übernimmt `factory/decisions/` eines Repositorys in seinen Space: Jede auf dem Basis-Branch gemergte Datei wird eine Entscheidung, ältere zuerst, mit ihren Themen, Tickets und Ablösungen, und ein zweiter Lauf übernimmt nur die seither gemergten Dateien. Eine `Supersedes:`-Zeile, die eine Datei nennt, die der Ordner nicht enthält, bleibt im Text der Entscheidung und wird als `unresolved_supersedes` gemeldet.
