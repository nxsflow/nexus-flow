# 2026-12-10 · NXS-423 · Alpha tags leave the admins-only tag rule, and release.yml starts on no alpha tag

- Decided by: Carsten (option A on NXS-423)
- Why: alpha.yml creates its tag with `GITHUB_TOKEN`, which the ruleset "release tags: admins only" refused; alpha tags (`v*-alpha.*`) move to a ruleset of their own that allows creation and still restricts update and deletion, and release.yml's push trigger becomes `["v*", "!v*-alpha.*"]`, so an alpha tag pushed by hand starts no beta-ring release. Beta and stable tags stay admins-only.
- Instead of: the GitHub Actions integration as a bypass actor on "release tags: admins only", which would let any workflow with `contents: write` create or move every `v*` tag, stable releases included
- Topics: release, ci, github
