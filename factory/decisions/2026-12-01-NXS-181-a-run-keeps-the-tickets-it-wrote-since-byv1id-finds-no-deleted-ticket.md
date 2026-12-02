# 2026-12-01 · NXS-181 · A run keeps the tickets it wrote, since byV1Id finds no deleted ticket

- Decided by: coder on NXS-181
- Why: a v1 item that was deleted becomes a deleted ticket, and v1 can still hold links to it, but an index of NoCentralDB finds no deleted object. So the store's move write path takes `MovedTickets`, the object ids of the tickets the run wrote, by v1 id. A ticket the run does not hold there is looked up through `byV1Id`, so a run that carries on (NXS-186) can start from the index.
- Instead of: looking every ticket up through `byV1Id`, which refuses a link to a deleted ticket; or naming tickets by object id in the migrate crate, which would carry NoCentralDB's types above the store.
- Topics: migration, storage
