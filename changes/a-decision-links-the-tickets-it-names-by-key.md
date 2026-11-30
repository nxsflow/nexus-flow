---
type: added
---
[en]
`nxs decision add --ticket` accepts ticket keys such as `ka.42` and key ranges such as `ka.13..ka.23`, beside ticket ids such as `NEX-22`. A key that names exactly one ticket of the repository space links the decision to that ticket, so `subjects[].object` names the ticket and `status` reads `ok` in `nxs decision add` and `nxs decision show`. A key no ticket holds, a key two tickets hold, and a ticket id such as `NEX-22` stay label only.
[de]
`nxs decision add --ticket` nimmt Ticket-Schlüssel wie `ka.42` und Schlüsselbereiche wie `ka.13..ka.23` an, neben Ticket-IDs wie `NEX-22`. Ein Schlüssel, den genau ein Ticket des Repository-Space trägt, verknüpft die Entscheidung mit diesem Ticket: `subjects[].object` nennt das Ticket, und `status` lautet `ok`, in `nxs decision add` und `nxs decision show`. Ein Schlüssel, den kein Ticket trägt, ein Schlüssel, den zwei Tickets tragen, und eine Ticket-ID wie `NEX-22` bleiben reine Bezeichnungen.
