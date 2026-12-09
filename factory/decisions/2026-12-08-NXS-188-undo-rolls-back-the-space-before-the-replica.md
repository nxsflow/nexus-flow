# 2026-12-08 · NXS-188 · An undo rolls back the space before the replica

- Decided by: coder on NXS-188
- Why: the marker names the run, so an undo that stops half way keeps it and a second `--undo` finishes the space's part (a deleted ticket and a superseded decision are not written again) before it restores the header and removes the marker
- Instead of: RFC 0008's listed order, header and marker first, after which an undo that stopped could no longer find its run
- Topics: migration
