# 2026-12-28 · NXS-647 · Every sync of a device writes the device's missing own records, and gives a tag-only record its role

- Decided by: coder on NXS-647
- Why: the own records of NXS-451 were written once, in one step of the setup of `nxs sync` and in the merge's catch-up, for the spaces the device held then; a setup that stopped after the pairing, or a space that reached the device later, left it without role and tag for good. `Engine::sync` on a device (not a session) now runs `members::own::write` once nothing is behind, and waits again when it wrote one; like the origin step, a failure fails no sync and the next one tries again. A record that holds a tag and no role, as `nxs member retag` writes for a member nexus-flow did not add, gets the role another device of the account holds and keeps its tag; only a member of kind device writes its own record. The setup keeps its explicit step, which fails the setup on an error.
- Instead of: a repair command of its own, which a person would have to know to run; or writing the record only in the setup's later steps, which still misses a space that arrives after the last of them.
- Topics: pairing, roles, sync
