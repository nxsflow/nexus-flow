# 2026-12-01 · NXS-292 · An empty decision list prints one line in Markdown, and no heading

- Decided by: coder on NXS-292
- Why: an empty Markdown answer cannot be told from a failed command. `nxs decision list --md`, with or without `--full`, prints "No decisions are recorded." when no filter is given and "No decision matches the filters." when `--current`, `--ticket`, `--topic` or `--since` is, so the line is true in both cases. A non-empty list prints no heading, so the empty one prints none either. JSON stays `{"decisions":[]}`. `nxs prime` keeps the heading alone for an empty part (NEX-130), since it renders the list, not the command.
- Instead of: a heading above the line, as the ticket first suggested, which only the empty list would carry; or one sentence for both cases, which would say no decisions are recorded when a filter only excluded them.
- Topics: decisions, output, cli, v2
