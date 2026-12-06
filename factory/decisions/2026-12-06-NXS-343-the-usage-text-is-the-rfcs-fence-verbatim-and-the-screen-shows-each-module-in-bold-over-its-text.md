# 2026-12-06 · NXS-343 · The usage text is the RFC's fence verbatim, and the screen shows each module in bold over its text

- Decided by: coder on NXS-343
- Why: RFC 0003, "`nxs prime`", says `text` is the module's text as Markdown and that the screen shows the same parts in the same order, but not where a text starts and ends or how the screen lays the part out. Each `text` is the content of the `text` fence under its RFC's "In `nxs prime`", byte for byte, its four-space indented command lines included, which make them a code block in Markdown; a test reads the fences from `docs/rfc/` and compares, so the binary and the RFC cannot drift apart. The screen shows "Using nxs" as a title, then each module's name in bold, its text below it unchanged, and a blank line before the next module and the next part.
- Instead of: stripping the indentation and wrapping the commands in a fence of their own, which changes the text the RFC owns; reading the texts from the RFC at build time, which would make a change to the RFC reach the binary without a review of the binary; a screen that indents each text under its module name
- Topics: prime, cli-output
