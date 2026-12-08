---
type: added
---
[en]
A ticket shows its focus: `direct` when it serves a goal in focus, `inherited` through its epic or as an unresolved dependency of such a ticket, `none`, or `null` for a reader without the coordination space, and `focus_goal`, the first goal in the order it serves or inherits, with its position. `nxs ticket next` ranks goal 1's work first, then goal 2's, then the rest, after claimed work and before priority. `nxs ticket list --focus` lists the tickets in focus in the order of their goals, and `--goal <goal>` the tickets that serve one goal.
[de]
Ein Ticket zeigt seinen Fokus: `direct`, wenn es einem Ziel im Fokus dient, `inherited` über sein Epic oder als offene Abhängigkeit eines solchen Tickets, `none`, oder `null` für einen Leser ohne den Koordinationsraum, und `focus_goal`, das erste Ziel in der Reihenfolge, dem es dient oder das es erbt, mit seiner Position. `nxs ticket next` reiht die Arbeit für Ziel 1 zuerst ein, dann die für Ziel 2, dann den Rest, nach der begonnenen Arbeit und vor der Priorität. `nxs ticket list --focus` listet die Tickets im Fokus in der Reihenfolge ihrer Ziele, `--goal <goal>` die Tickets, die einem Ziel dienen.
