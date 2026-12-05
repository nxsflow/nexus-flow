---
type: added
---
[en]
`nxs request link <request> <ticket>` links a ticket of the repository to a request, and `nxs request unlink <ticket>` clears it. Both print the ticket as `nxs ticket show` does. A ticket's JSON now names its request with `id`, `key`, `relation` (`serves` when the request is addressed to the ticket's repository, `waits` otherwise) and `status`; a reader that cannot read the request, such as a role session, sees its `id` and `null` for the rest. When the request serves a goal and the ticket serves none, linking makes the ticket serve that goal too. `nxs request show` lists the linked tickets with their "done" and "on main".
[de]
`nxs request link <request> <ticket>` verknüpft ein Ticket des Repositorys mit einer Anfrage, und `nxs request unlink <ticket>` löst die Verknüpfung. Beide geben das Ticket aus wie `nxs ticket show`. Das JSON eines Tickets nennt jetzt seine Anfrage mit `id`, `key`, `relation` (`serves`, wenn die Anfrage an das Repository des Tickets gerichtet ist, sonst `waits`) und `status`; wer die Anfrage nicht lesen kann, etwa eine Rollen-Session, sieht ihre `id` und für den Rest `null`. Dient die Anfrage einem Ziel und das Ticket noch keinem, dient das Ticket nach dem Verknüpfen auch diesem Ziel. `nxs request show` listet die verknüpften Tickets mit „done“ und „on main“.
