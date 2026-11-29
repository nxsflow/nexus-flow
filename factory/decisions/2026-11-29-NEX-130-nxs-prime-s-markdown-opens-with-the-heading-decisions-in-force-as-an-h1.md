# 2026-11-29 · NEX-130 · nxs prime's Markdown opens with the heading Decisions in force as an H1

- Decided by: coder on NEX-130
- Why: RFC 0003, "`nxs prime`", names the heading "Decisions in force" but not its level, nor what an empty part prints. v1's `nxs prime` composes one section per module, each opening with an H1, so the decisions part is `# Decisions in force`, a blank line, then the lines `nxs decision list --current --md` prints, byte for byte. Without a decision in force it prints the heading alone, and JSON prints `{"decisions":[]}`. The JSON is `nxs decision list --current`'s object as it is, so a reader of one reads the other; the parts RFCs add later become keys beside `decisions`.
- Instead of: `## Decisions in force`, a level that assumes a document title no part of prime has yet; or a line such as "_None._" under an empty heading, text the RFC does not give.
- Topics: decisions, output, prime, v2
