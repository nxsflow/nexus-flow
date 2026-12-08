# 2026-12-08 · NXS-306 · Decision show lists every subject a decision has

- Decided by: Carsten (option (a))
- Why: a moved v1 memory has `tickets` "no ticket" and its references as subjects, so a `show` listing only the subjects `tickets` names showed none while `--ticket` found the decision. `show` lists the subjects `tickets` names first, in its order, then the rest by label. Written into RFC 0003.
- Instead of: copying the references into `tickets`, which departs from RFC 0003's mapping of a memory; leaving `show` and `--ticket` to disagree.
- Topics: decisions, migration, json
