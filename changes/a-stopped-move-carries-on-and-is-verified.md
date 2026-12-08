---
type: added
---
[en]
The move from v1 can run again: a run that stopped carries on from the op after the last one it wrote and gives the space an uninterrupted run gives, a complete run reports `already_complete`, and an undone run is followed by a new one. Every run ends with a check of tickets, notes, memories, decision files, closed items and records against v1; a difference sets the run to `verificationFailed`, lists the v1 and the space value, and later runs refuse with `verification_failed`.
[de]
Der Umzug von v1 kann erneut laufen: Ein abgebrochener Lauf macht nach der letzten geschriebenen Op weiter und ergibt denselben Space wie ein ununterbrochener Lauf, ein abgeschlossener Lauf meldet `already_complete`, und auf einen rückgängig gemachten Lauf folgt ein neuer. Jeder Lauf endet mit einer Prüfung von Tickets, Notizen, Memories, Entscheidungsdateien, geschlossenen Items und Records gegen v1; eine Abweichung setzt den Lauf auf `verificationFailed`, nennt den Wert aus v1 und den aus dem Space, und spätere Läufe brechen mit `verification_failed` ab.
