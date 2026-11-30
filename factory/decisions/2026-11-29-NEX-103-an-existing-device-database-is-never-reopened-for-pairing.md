# 2026-11-29 · NEX-103 · An existing device database is never reopened for pairing, a waiting one gives its invitation again, and the device commands refuse as the member commands do

- Decided by: coder on NEX-103
- Why: the owner decided the probe that tells a device of an account from one waiting to be paired (NXS-275); around it, the store opens a new database with `OpenOptions::pairing()` and an existing one without it, so a device of an account is only read. A waiting one gives its invitation again, so a lost invitation needs no deleted database. `--answer` on a device without a database is `validation`; `device pair` on a member that may not pair, or for an invitation that is not a waiting device's, is `forbidden`, as for the member commands (NEX-99).
- Instead of: opening every database with `pairing()`, which marks an existing device as one that joins an account; refusing `--request` on any existing database, which strands a device whose invitation was lost.
- Topics: devices, nocentraldb, cli, v2
