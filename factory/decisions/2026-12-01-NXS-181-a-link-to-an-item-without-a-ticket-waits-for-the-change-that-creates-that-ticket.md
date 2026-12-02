# 2026-12-01 · NXS-181 · A link to an item without a ticket waits for the change that creates that ticket

- Decided by: coder on NXS-181
- Why: RFC 0008 writes, for each op, the difference the op made to v1's views, and creates a ticket at its item's first op. But v1 holds an edge to an item whose first op comes later in v1's order, and a ticket can link only to a ticket that exists. So the replay leaves such a link out of the ticket and keeps the item waiting. The change that creates the linked item's ticket also writes the links that waited for it, with that op's author and time. An edge or label op on an item that v1's views hold no row for yet writes its record alone, with `noEffect`, and the item's ticket takes the edge or label when it is created. A link to an item v1 never holds stays out of the space, and the op's record keeps it. After the last op, every ticket equals v1's fold for every link whose target v1 holds.
- Instead of: creating the target's ticket at the edge op, which mints keys out of the order of the items' first ops; or dropping the link, which loses what v1 shows.
- Topics: migration, tickets
