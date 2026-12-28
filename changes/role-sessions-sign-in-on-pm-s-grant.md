---
type: feature
tickets: [NXS-463]
---
A role session signs in to manufakt.io on pm's grant: pm confirms its code, not the person, and
pm revokes the role session's grant when it removes the session or ends its own.

## Problem
Every agent session that synced through manufakt.io's relay needed the person to confirm a device
code of its own, so a pm running several role sessions made the person the bottleneck of every
lane, again each time a sign-in ended.

## Use
pm, signed in, runs `nxs sign-in --grant`, which prints `{stage, session, grant}`, and hands the
grant id to the role session with its task. The role session runs
`nxs sign-in --device --grant <id>` and hands pm the `user_code` it prints; pm runs
`nxs sign-in --confirm <user_code> --member <member>`, which prints
`{stage, session, state: "confirmed", session_name, session_id, member, linked}`; the role session
then runs `nxs sign-in --device --wait`. Without `--member` the grant is kept pending and
`linked` is `false`. Past the broker's 20 session grants per pm grant either step
fails with `too_many_sessions`. A role session that went 12 hours without a refresh signs in
again under the same grant id, and once pm's grant ended under pm's new one; pm confirms either,
and the role session's `sign_in_required` names both. A pm whose own sign-in ended is told that
pm must sign in again.
`nxs member remove <member>`, run as pm, also revokes the grant pm confirmed for that member and
prints `session_revoked`; a revocation that fails is reported as `false` and does not stop the
removal. pm's `nxs session end` revokes every role session's grant under its own.
