---
type: added
---
[en]
`nxs ticket show` derives `ready`, `blocked` and `deferred` and the flags `cycle`, `holder_gone` and `pr_closed_unmerged`. A dependency blocks until it is done and on main, or closed as canceled or replaced, or deleted; a ticket in a dependency cycle is flagged and blocked. Without a checkout, readiness behind a done dependency is `null`. `dependents` lists the tickets that depend on it.
[de]
`nxs ticket show` leitet `ready`, `blocked` und `deferred` sowie die Flags `cycle`, `holder_gone` und `pr_closed_unmerged` ab. Eine Abhängigkeit blockiert, bis sie erledigt und auf main ist, als abgebrochen oder ersetzt geschlossen oder gelöscht wurde; ein Ticket in einem Abhängigkeitszyklus wird markiert und blockiert. Ohne Checkout ist die Bereitschaft hinter einer erledigten Abhängigkeit `null`. `dependents` listet die Tickets, die von ihm abhängen.
