# 2026-12-13 · NXS-451 · A device that an app paired by scan writes its own role record

- Decided by: owner
- Why: an app outside nexus-flow, such as nexflow.it's, writes no `spaceMember` record when it pairs a device by scan. So the new device writes its own record in each space it was added to that holds none for it, copying the role another device of the same account holds in that space, and writes none where no such record exists. The device is a device of the same account, so it takes no role that account's devices do not already hold there, and `nxs prime` reads a session's role from its ad-hoc space, which this never touches. Option (a) of question 3. RFC 0001, "The role record", "Pairing through the relay".
- Departure: this departs from the NXS-275 rule that the member that adds another writes its record (2026-11-30-NXS-275-a-paired-device-is-admin-where-the-pairing-device-is-admin.md), for this one case; the rule still holds for every other pairing.
- Instead of: (b) writing no record, which leaves rows with `role: null` for good that every reader must handle; (c) letting only an app that writes nexus-flow's records through the seam scan for `nxs`, which excludes the phone the target picture names.
- Topics: pairing, roles, rfc
