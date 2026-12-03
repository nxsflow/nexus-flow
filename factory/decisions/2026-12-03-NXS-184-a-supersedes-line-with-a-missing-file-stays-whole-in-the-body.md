# 2026-12-03 · NXS-184 · A Supersedes line with a missing file stays whole in the body

- Decided by: coder on NXS-184
- Why: RFC 0008 keeps the text of a `Supersedes:` line that names a file the folder does not hold in `body`. The move keeps the line as written, in its place, when any name on it is missing, and still writes a supersession for each name the folder holds; each missing name is one `unresolved_supersedes` entry. A line whose names are all in the folder leaves the body.
- Instead of: a line rewritten to list only the missing names, which changes the file's text; or the line dropped once one name resolves.
- Topics: migration, decisions
