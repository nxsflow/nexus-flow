# 2026-12-08 · NXS-186 · Each op's change sets the run's last, and a run carries on from the records

- Decided by: coder on NXS-186
- Why: RFC 0008 has a run carry on "from the op after `last`" with the fold of the ops before it rebuilt from the log. Setting `last` in the same change as the op's record keeps the two from disagreeing after any stop. The tickets the stopped run wrote are found through the records of the ops that created them, which link them, so deleted tickets are found too; the flow and memory replays then fold the ops up to `last` without writing. The steps after the ops each skip what the space already holds: memory decisions by handle, title and body (they have no record), decision files by their record, closed tickets by their resolution; decision-file records continue after the positions already used. The run's ops are its flow and memory ops in v1's order, and `position` is their index.
- Instead of: deriving `last` from the highest record position, which leaves the run object out of step; or replaying a stopped run from the start, which RFC 0008 rules out.
- Topics: migration
