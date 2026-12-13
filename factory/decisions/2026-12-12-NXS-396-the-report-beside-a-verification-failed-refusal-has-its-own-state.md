# 2026-12-12 · NXS-396 · The report beside a verification_failed refusal has the state verification_failed

- Decided by: pm (on NXS-396, 2026-12-12)
- Why: the owner decided on NXS-394 that a `verification_failed` refusal prints the run's whole report beside the error, but none of the report's five states (`complete`, `already_complete`, `caught_up`, `checked`, `undone`) fits a refusal, and RFC 0008's sentence on `mismatches` ("empty unless `state` is a refusal with `verification_failed`") already assumes a state of its own. The report beside the refusal has a sixth state, `verification_failed`, and only it fills `mismatches`. Nothing that has shipped reads the list of states. RFC 0008 ("What the move reports") lists it.
- Instead of: the command's own state, `checked` under `--check`, which leaves a plain `nxs migrate` with no state that fits, since `complete` would claim a move that did not verify.
- Topics: migration
