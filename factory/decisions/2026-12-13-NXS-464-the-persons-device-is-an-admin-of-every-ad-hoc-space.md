# 2026-12-13 · NXS-464 · The person's device is an admin of every ad-hoc space

- Decided by: owner
- Why: with one ad-hoc space per role (NXS-442), pm would stay the last admin of every role space it created, so `nxs session end` refuses its end (NXS-310), and a later pm had no way to become admin of those spaces. When pm adds the person's device as admin of each role space it creates (the device already administers pm's own space), pm leaves cleanly, the device makes the next pm admin, and the person keeps control of every space their agents use. RFC 0001, "Roles in a space".
- Instead of: a handover in which each pm admits its successor as admin before it ends; or spaces left without an admin when pm ends, which gives up their reuse.
- Topics: sessions, spaces, roles
