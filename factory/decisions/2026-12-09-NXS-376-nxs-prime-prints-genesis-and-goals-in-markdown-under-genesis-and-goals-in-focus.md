# 2026-12-09 · NXS-376 · nxs prime prints genesis and goals in Markdown under "Genesis" and "Goals in focus"

- Decided by: pm, on NXS-376, as coder on NXS-376 proposed
- Why: RFC 0003, "`nxs prime`", gives the JSON of the genesis and goals parts and says only that each Markdown part stands under an H1. In Markdown the genesis part is `# Genesis` and the goals part `# Goals in focus`, each followed by the file's text unchanged with `full`, by "Read `factory/GENESIS.md`." (or `factory/GOALS.md`) with `pointer`, and by "`factory/GENESIS.md` is not in the working tree." for a missing file with `full`. The screen shows the same headings without `#`, and the pointer and missing-file lines dimmed and without backticks. RFC 0003 can take this text when it is next revised.
- Instead of: no heading of its own, with the file's own H1 as the part's heading; a pointer line that also says when to read the file; leaving the parts out of Markdown until the RFC names them
- Topics: prime, cli-output
