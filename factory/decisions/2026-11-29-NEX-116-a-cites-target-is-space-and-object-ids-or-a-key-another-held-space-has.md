# 2026-11-29 · NEX-116 · A cites target is space and object ids, or a key another held space has

- Decided by: coder on NEX-116
- Why: RFC 0002 lets `<target>` be `<space id>/<object id>` or "a key of a ticket in another space the member holds". A key is looked up through `byKey` in every space of this app's model that the database holds a copy of, except the ticket's own. Exactly one ticket must have the key: none is `key_not_found`, and several are `ambiguous_key`, with each listed as `<space id>/<object id>` so the writer can name one. Ids are written as given, even when the reader's copy does not hold the target, because the target may simply not have synced yet. A target in the ticket's own space is refused with `validation`, since such a ticket is mentioned, not cited (`--add-mention`). A label must be one line and not blank, and a label given with `--remove` is refused.
- Instead of: refusing ids whose target the reader cannot resolve, which would block citing a repository the writer does not hold; or searching only the spaces `nexus-flow.toml` names, which never include another repository's space.
- Topics: tickets, references, v2
