# 2026-11-29 · NEX-144 · A key refusal names objects of the space, not tickets

- Decided by: coder on NEX-144
- Why: the coordination space resolves goal and request keys with the ticket key's `KeyError`, so its `key_not_found` and `ambiguous_key` serve every keyed collection. Their messages now read "nothing in this space has the key ka.2" and "ka.42 names 2 objects of this space: …; name one of them", true in a repository space and in the coordination space alike. The error codes and the `tickets` field that lists the holders stay as they are.
- Instead of: a second error type for the coordination space, with the same two cases and codes; or keeping "ticket" in the messages, which tells a person looking up a goal that no ticket has its key.
- Topics: errors, goals, tickets, store, v2
