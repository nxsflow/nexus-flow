# 2026-11-29 · NEX-116 · nxs labels a held target with its repository name, or its key and title

- Decided by: coder on NEX-116; provisional, since the label is stored and readers without the target see it
- Why: RFC 0002 says `nxs` labels a target it resolves itself, and gives `nexus-flow ka.12` as an example. When the coordination space holds a repository record whose `space` is the target's space, the label is `<repository name> <key>`. Otherwise no name is known, and the label is `<key> <title>`, the same way a goal's label is its key and title. A target the database does not hold gets no label unless the writer gives one with `--label`. A label is written once, with the reference. Citing the same target again writes no second object: the stored label stays unless a new `--label` replaces it.
- Instead of: the space id as the name, which no person reads; or refusing a key citation without a coordination space.
- Topics: tickets, references, v2
