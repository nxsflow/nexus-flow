# 2026-11-29 · NEX-103 · A paired device's record takes the pairing device's role, `owner` when it has none, and one free tag in every space

- Decided by: coder on NEX-103
- Why: NoCentralDB adds a paired device as admin to every space where the pairing device is an admin, and writes no `spaceMember` record. With the working assumption of NEX-275, `nxs device pair` writes that record, as the member that adds another does (RFC 0001, "The role record"). A pairing device without a record of its own, such as one that created a space before `nxs init` wrote one, gives `owner`, the role RFC 0001 gives the owner's devices, which are admins. The new device gets one free tag, the same in every space, as `nxs member add` gives one (RFC 0002, "Ticket ids").
- Instead of: no record for a pairing device without one; a tag picked per space.
- Topics: devices, members, tags, v2
