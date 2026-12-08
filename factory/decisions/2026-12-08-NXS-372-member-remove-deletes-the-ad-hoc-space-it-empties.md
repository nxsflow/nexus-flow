# `nxs member remove` deletes the ad-hoc space it empties

- Date: 2026-12-08
- Ticket: NXS-372
- Decided by: the owner (option A)

## Decision

`nxs member remove` deletes a role session's ad-hoc space when the removed session was the only member of that space besides its admin. The request copies in the space go with it; the repository space still holds the originals.

After pm has removed its sessions, it is no longer the last admin of any ad-hoc space, so `nxs session end` ends it cleanly. The `conflict` refusal of NXS-310 stays in place as a guard.

## Not taken

- B: `session end` deletes the ad-hoc spaces whose last admin it is. Ending a session would then delete things, and a role session that is still running would lose its role record.
- C: before pm's session ends, the admin role passes to the device that added the session. That device then has to take part in the session's end, and the spaces stay behind with nobody to clean them up.
