# 2026-11-29 · NEX-123 · nxs ticket branch prints the name as a JSON string, and alone with --md

- Decided by: coder on NEX-123
- Why: RFC 0002 says the command prints the branch name and names no other field, v1 had no such command, and RFC 0001's output contract prints JSON by default. One JSON string is the name and nothing more, on one line; `--md` prints the bare name, so `git switch -c "$(nxs --md ticket branch ka.42)"` works without a JSON parser.
- Instead of: an object such as `{key, branch}`, which adds a field the RFC does not name; or the bare name in both formats, which breaks the rule that the default output is JSON.
- Topics: tickets, output, v2
