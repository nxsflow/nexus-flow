# 2026-12-09 · NXS-375 · A decision's subjects are read through an index byDecision on decisionsSubject

- Decided by: coder on NXS-375
- Why: `show` lists every subject a decision has (NXS-306), and a moved memory's subjects are not named by its `tickets`, so `byLabel` over the labels of `tickets` (NEX-129) cannot find them. NoCentralDB reads objects only by id or through a declared index with its equality prefix fixed, so `decisionsSubject` gets `byDecision` on `decision`, `equal: 1`, `scope: "space"`, as `decisionsTopic` has. Adding an index is additive (model version 14, the same model id), and the subjects written before it are found by it too. No command or seam symbol names it. A label is listed once, with the first subject the index returns for it.
- Instead of: reading every subject of the space, which no declared index of `decisionsSubject` serves without fixing a label or a ticket; or copying a memory's references into `tickets`, which departs from RFC 0003's mapping of a memory (NXS-306).
- Topics: decisions, model, store, v2
