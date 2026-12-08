# 2026-12-08 · NXS-356 · next-version also computes a beta, which is never skipped

- Decided by: coder on NXS-356
- Why: The ticket asks for the alpha and beta numbers from the tags. `cargo xtask next-version --beta` gives `v<target>-beta.N` with `N` one above the highest beta tag of the target, by the same target rule as the alpha. Only an alpha is skipped when its fragments since the previous alpha are all `internal`: pm sets a beta deliberately after the owner's approval. With `--json` the answer is `skip`, `reason`, `target`, `n`, `version`, `tag`, `previous` (the nearest tag of the same stage), `last_release` and `fragments`.
- Instead of: alphas only, as NoCentralDB's `next-version.mjs` does, leaving the beta number to be counted by hand.
- Topics: release, versioning
