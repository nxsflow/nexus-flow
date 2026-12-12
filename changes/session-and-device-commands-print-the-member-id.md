---
type: feature
tickets: [NXS-286]
facade: breaking
---
`nxs session start`, `nxs session complete-pairing`, `nxs session invitation`, `nxs device join`
and `nxs device pair` print the member's own id instead of `null`.

## Problem
A new session, pm waiting to be paired and a device joining an account printed `member: null` or
`member_id: null`: NoCentralDB could not tell a member its own id before an admin added it, so a
session learned its id only after its first sync, and `nxs device pair` printed `null` when it
added the device to no space.

## Use
The JSON field `member` of `nxs session start` (with and without `--role pm --pairing`),
`nxs session complete-pairing` and `nxs session invitation`, and the field `member_id` of
`nxs device join --request`, `nxs device pair` and `nxs device join --answer`, now always hold the
member's id, 64 hex digits: the id `nxs member add` and `nxs member list` show for that member, the
same before and after a pairing. With `--md` the id is printed in place of "known once pm has
added it". In the seam, `SessionStarted::member`, `SessionPairingStarted::member`,
`DeviceJoining::member_id` and `DevicePaired::member_id` are a `String` instead of an
`Option<String>`.
