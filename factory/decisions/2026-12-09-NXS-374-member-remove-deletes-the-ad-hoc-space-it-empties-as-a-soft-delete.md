# 2026-12-09 · NXS-374 · Member remove deletes the ad-hoc space it empties as a soft delete

- Decided by: pm, on coder's proposal
- Why: NoCentralDB 0.4.0-beta.2 can neither delete a space nor let its last admin leave, so the space delete that decision 2026-12-08-NXS-372 assumes cannot be built. `nxs member remove` therefore deletes, in one change, every `spaceMember` record and the `spaceKind` marker of the ad-hoc space it leaves with no member but its admin, and `nxs session end` skips a space of nexus-flow's model that holds no marker and no member but its own. It still refuses with `conflict` for every other space it is the last admin of. The emptied space stays at the relay, encrypted and unread, as RFC 0009 already says of ad-hoc spaces ("An ad-hoc space outlives its session at the relay"). `nxs member remove` prints the same row, with no new field. Once NoCentralDB can delete a space, the real delete replaces this one.
- Instead of: waiting for NoCentralDB to delete a space, which keeps pm's session from ending until then; reopening NXS-372 for `session end` deleting spaces or handing the admin role to the device.
- Topics: sessions, members, ad-hoc-spaces
