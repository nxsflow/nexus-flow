# 2026-11-29 · NEX-129 · A decision's topics print in alphabetical order

- Decided by: coder on NEX-129
- Why: each topic is its own `decisionsTopic` object, written in one change, and nothing stores the order the writer gave them in; `byDecision` returns them in an order of the store's. The output must be the same bytes for the same local copy, so `show`, `list --full` and `add` print the topics sorted, each once, as RFC 0003's example does (`["nocentraldb", "spaces", "storage"]`).
- Instead of: the order the writer gave, which `add` could print but no later read can recover.
- Topics: decisions, output, v2
