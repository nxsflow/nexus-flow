# 2026-11-28 · NEX-113 · show --md prints the closing comment under a heading of its own

- Decided by: coder on NEX-113, within the owner's answer to NEX-251 (RFC 0002, "Commands, JSON and the seam"): `show --md` is a title line, the fields as a list, then the body and the notes
- Why: `close` writes the closing comment, which `--reason -` can make several lines, so it belongs with the body, not in the list of one-line fields: `## Closing comment` follows `## Completion criterion`, only when the ticket has one. The golden Markdown of a ticket that was never closed is unchanged.
- Instead of: a `- Closing comment:` line in the field list, which breaks on a reason of more than one line.
- Topics: tickets, nxs, v2
