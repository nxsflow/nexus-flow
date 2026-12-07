---
type: fix
tickets: [6j6v.yt1a]
introduced: cycle
facade: none
---
On the new engine, a session that cannot be started now says why instead of timing out in silence.

## Symptom
The session start timed out in silence.

## When
The chat store, the declarations, the sidecar bundle or the session backend refused a start; for example, on a development instance without a user-level persona folder, which knows no persona declared only at user level.

## Cause
A start refused by one of these ports was neither logged nor shown in the run's status.

## Fix
The service log names the run, the session and the port that refused, once, and `nxc status` shows the member as could not be started, with the port and since when, until the session starts or the run ends. `nxs sync daemon status` now names the user-level persona folder an instance reads, and on a development instance where that folder does not exist it says so.
