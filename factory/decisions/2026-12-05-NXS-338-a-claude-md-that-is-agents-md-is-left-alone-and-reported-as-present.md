# 2026-12-05 · NXS-338 · A CLAUDE.md that is AGENTS.md is left alone and reported as present

- Decided by: Carsten
- Why: the owner answered "(a)" on NXS-338 (comment of 2026-12-05 19:12:08 UTC) to the question from building PR #372: when `CLAUDE.md` is a symbolic link to `AGENTS.md`, or otherwise the same file, `nxs init` leaves it alone and reports `claude_md: present`. Claude Code already reads `AGENTS.md`, and so the `nxs prime` line, through the link, and appending `@AGENTS.md` would make `AGENTS.md` import itself. RFC 0001, "Creating and finding a space", carries the rule.
- Instead of: a new value `claude_md: linked`; replacing the link with a `CLAUDE.md` that holds only `@AGENTS.md`.
- Topics: init, agents-md, v2
