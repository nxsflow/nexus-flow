# 2026-12-04 · NXS-289 · With no CODEOWNERS file, codeowners stays null and the Markdown says so

- Decided by: Carsten (on NXS-289, 2026-12-04)
- Why: a repository with no CODEOWNERS file has the largest gap, nothing code-owned, and `"codeowners": null` alone showed it as no report at all. The JSON keeps `null`, as RFC 0006 says; the human output (`--md`) of `nxs factory install` adds a line saying that the repository has no CODEOWNERS file (RFC 0006, "Installing the shipped defaults").
- Instead of: reporting `{"file": null, "uncovered": [every shipped path]}`; leaving the output as it is.
- Topics: factory, codeowners
