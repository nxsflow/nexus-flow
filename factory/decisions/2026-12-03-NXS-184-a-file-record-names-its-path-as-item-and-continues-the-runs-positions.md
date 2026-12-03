# 2026-12-03 · NXS-184 · A file record names its path as item and continues the run's positions

- Decided by: coder on NXS-184
- Why: RFC 0008, "The decision files", gives the file's path as `origin` and `item` and `decision-file:<blob>` as `kind`, which tells a second run the blob it moved; the records table's "the decision file's name" and bare `decision-file` are read as that section's shorter form. The caller passes the first position, so the files' records follow the run's ops in `byRun`. A file record carries no author, signature, provenance or payload, whose content is in git, and its outcome is `applied`.
- Instead of: the file name alone as `item`, which another folder could share; or positions from 0, which interleave with the ops' records.
- Topics: migration, decisions
