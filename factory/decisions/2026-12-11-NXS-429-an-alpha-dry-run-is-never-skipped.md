# 2026-12-11 · NXS-429 · An alpha dry run is never skipped, and says when a real alpha would be

- Decided by: coder on NXS-429, at pm's request
- Why: a dry run of `alpha.yml` exists to prove the build, the signing and the self-verify, and a commit whose fragments since the previous alpha are all `internal` skipped it in `meta`, so it proved nothing. `cargo xtask next-version --dry-run` computes the alpha a dry run builds, and its notes, even where a real alpha would be skipped: the same version and tag rules, with the skip's reason in the answer's `real_alpha_skip`. `meta` passes `--dry-run` only in a dry run and says in a notice that a real alpha of the commit would be skipped. A real alpha never passes it, so its skip (NXS-356) stands, and the version a dry run builds is never tagged or released.
- Instead of: leaving a dry run skipped on such a commit, or a dry run deriving its own version in the workflow's shell, which would copy next-version's rules into bash.
- Topics: release, alpha, ci
