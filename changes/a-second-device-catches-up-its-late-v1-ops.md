---
type: added
---
[en]
`nxs migrate` on a second device of a v1 workspace that another device already moved now catches up the ops only its replica holds: each lands in the space as one change with its migration record. Where v2 changed a value since the move, v2's value stays, and the run reports the late op's value and the space's as a late conflict. A note redacted by a late op is withheld, even when it already moved with its text.
[de]
`nxs migrate` auf einem zweiten Gerät eines v1-Arbeitsbereichs, den ein anderes Gerät schon umgezogen hat, holt jetzt die Ops nach, die nur seine Replik kennt: Jede landet als eine Änderung mit ihrem Migrationsdatensatz im Space. Wo v2 einen Wert seit dem Umzug geändert hat, bleibt der Wert aus v2, und der Lauf meldet den Wert der späten Op und den des Spaces als späten Konflikt. Eine Notiz, die eine späte Op schwärzt, wird zurückgehalten, auch wenn sie schon mit ihrem Text umgezogen ist.
