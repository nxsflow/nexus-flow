# 2026-12-03 · NXS-182 · A note before its item's first op waits for the change that creates the ticket

- Decided by: coder on NXS-182
- Why: a note can only be written to a ticket that exists, and v1 folds a `note_add` whose item has no row yet. Writers that saw the item put the note after it in v1's order, so this happens only in a log v1's own writers would not produce. As NXS-181 does for links, the note's op writes its record alone, with `noEffect` (or `withheld`), and the change that creates the item's ticket also writes the notes that waited for it, each with its own author and time. A note on an item v1 never holds stays out of the space, and its op's record keeps it.
- Instead of: refusing the op, which stops the run on a log v1 reads; or dropping the note, which loses what v1 shows once the item exists.
- Topics: migration, tickets
