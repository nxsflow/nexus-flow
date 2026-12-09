# 2026-12-09 · NXS-385 · A device paired for manufakt.io gets the pairing device's role

- Decided by: Carsten (on NXS-385, 2026-12-09)
- Why: when a repository starts on manufakt.io, its browser is the first device, creates the account and must be admin to pair `nxs` in as admin, so a fixed writer role for every device paired for manufakt.io fits only one of the two ways in. The browser is a device of the person like any other and keeps NXS-275's rule; when manufakt.io wants fewer rights there, the browser lowers its own role to writer (RFC 0001, "Roles in a space", "Joining a further device").
- Instead of: a role `app`, a NoCentralDB writer, for a device paired for an app, set by a flag on `nxs device pair` or a field in the invitation.
- Topics: members, manufakt
