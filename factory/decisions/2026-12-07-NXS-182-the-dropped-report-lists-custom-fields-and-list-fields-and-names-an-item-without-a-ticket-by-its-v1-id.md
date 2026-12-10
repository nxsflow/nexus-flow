# 2026-12-07 · NXS-182, NXS-319 · The dropped report lists custom fields and list fields, and names an item without a ticket by its v1 id

- Decided by: Carsten, on NXS-319 (2026-12-07), option B, as pm recommended
- Why: the report is there to tell a user what did not move, and list fields did not move either. `FlowReplay::dropped` gives one entry per ticket and field v1 folded: `what: "custom_field"` with the last value as a string, empty when the field was cleared, and `what: "list_field"` with the last list value as an array of strings, the entries' values in v1's order, empty when the list was cleared, since the ticket still held it. Entries come by ticket, then `what`, then field, bytewise. A field of an item that has no ticket is named by the item's v1 id, as a moved memory names an item that did not move (NXS-183). Chunks and thread links are dropped into their records too, but are not listed; their records keep their ops.
- Instead of: listing custom fields only and amending RFC 0008 to say that list fields are kept only in their records (option A); or leaving out a cleared field, which hides that a ticket held one.
- Topics: migration, report
