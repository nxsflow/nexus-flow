# 2026-11-30 · NXS-116 · nxs labels a resolved ticket with its repository name, or its key and title

- Decided by: Carsten, on NXS-116 (2026-11-30), as pm recommended
- Why: RFC 0002 says `nxs` labels a target it resolves itself, and gives `nexus-flow ka.12` as its example. When the caller gives no `--label` and the coordination space has a repository record whose `space` is the target's space, the label is `<repository name> <key>`. When no record names that space, the label is `<key> <title>`, the same way a goal's label is its key and title. A target the database does not hold gets no label unless the writer gives one. The label is written with the reference, and readers that cannot reach the target show it. RFC 0002, "References out of the space", now says so.
- Instead of: (b) always `<key> <title>`, which does not say which repository the ticket belongs to.
- Topics: tickets, references, v2
