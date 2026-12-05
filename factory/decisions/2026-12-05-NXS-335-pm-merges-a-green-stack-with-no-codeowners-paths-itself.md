# 2026-12-05 · NXS-335 · pm merges a green stack with no CODEOWNERS paths itself

- Decided by: Carsten (2026-12-05, on the daily note), adopting pm's recommendation
- Why: a stack of test and feature code that touches no CODEOWNERS path carries the same risk as a single feature PR, which pm already merges itself; the owner's card for such a stack only made it wait. pm merges the top of a stack itself ("Merge stack") when no PR in the stack touches a path in `.github/CODEOWNERS`, no PR touches `docs/rfc/` unless it only writes in the owner's own ticket answers, the top has a green full gate, and pm announced the merge to the coordinator first. Every other stack still waits for the owner, who approves and merges its top as before. CODEOWNERS and branch protection keep pm from merging anything they cover, so this widens no merge right the owner did not grant.
- Instead of: the owner approving and merging the top of every stack, as the merge-train rule of NXS-318 had it
- Topics: factory, merge
