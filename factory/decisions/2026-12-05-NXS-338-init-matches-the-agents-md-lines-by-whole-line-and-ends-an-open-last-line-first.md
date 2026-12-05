# 2026-12-05 · NXS-338 · Init matches the AGENTS.md lines by whole line and ends an open last line first

- Decided by: coder on NXS-338, a choice RFC 0001 leaves to the engine ("Creating and finding a space")
- Why: "no line of the file is this line" is read on the file's bytes split at `\n`, with a trailing `\r` dropped, so a CRLF file that holds the line counts as present and a line that only contains the text (such as `- Run ...` or `See @AGENTS.md`) does not; a file whose last line has no newline gets one before the appended line, so the line stands on its own; no blank line is added, since the RFC allows no other change; a file that cannot be read or written fails `init` as `Error::Install`, as the factory's files do
- Instead of: matching the text anywhere in a line; trimming whitespace before comparing; adding a blank line before the appended line; a new error variant for the two files
- Topics: init, agents, prime
