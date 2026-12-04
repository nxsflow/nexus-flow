# 2026-12-03 · NXS-182 · The dropped report lists custom fields only, and names an item without a ticket by its v1 id

- Decided by: coder on NXS-182
- Why: RFC 0008 shows the report's `dropped` entry only as `what: "custom_field"`, with the field and its last value. `FlowReplay::dropped` gives one entry per ticket and custom field v1 folded, by ticket and then field, bytewise; the value is v1's last one, empty when the field was cleared, since the ticket still held it. A field of an item that has no ticket is named by the item's v1 id, as a moved memory names an item that did not move (NXS-183). List fields, chunks and thread links are dropped into their records too, but the RFC names no `what` or value shape for them, so they are not listed until pm settles it; nothing of them is lost, since their records keep their ops.
- Instead of: inventing `list_field`, `chunk` and `thread_link` entries the RFC does not name; or leaving out a cleared field, which hides that a ticket held one.
- Topics: migration, report
