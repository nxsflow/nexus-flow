---
type: fixed
---
[en]
`nxs ticket work` records when it set a PR's state, and `pr_closed_unmerged` compares that time with the ticket's close: a PR linked before the ticket closed and recorded closed without merge later now flags the ticket, even while other work keeps it closed. A PR linked before this release is judged by when it was linked, as before.
[de]
`nxs ticket work` hält fest, wann es den Zustand eines PR gesetzt hat, und `pr_closed_unmerged` vergleicht diese Zeit mit dem Schließen des Tickets: Ein PR, der vor dem Schließen verknüpft und später als ohne Merge geschlossen erfasst wurde, markiert das Ticket jetzt, auch wenn andere Arbeit es geschlossen hält. Ein vor dieser Version verknüpfter PR wird wie bisher danach beurteilt, wann er verknüpft wurde.
