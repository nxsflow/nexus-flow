# 2026-12-01 · NXS-181 · A moved ticket takes the parent v1 lists first

- Decided by: coder on NXS-181
- Why: v2's `parent` holds one ticket, but two replicas that set a parent concurrently can leave an item with two present `parent` edges in v1. The replay takes the first v1 lists (`parents_of`, by v1 id), else v1's retired `belongs_to`. The replay does not apply RFC 0002's checks that a parent is an epic and an epic has none, since v1 had its own rules and the move does not change what v1 held. Verification (NXS-186) compares the same choice.
- Instead of: refusing the workspace, or writing no parent for such an item.
- Topics: migration, tickets
