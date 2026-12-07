---
type: fix
tickets: [6j6v.k6nf]
introduced: 0.224.0
facade: none
---
On Linux, a session waiting on a patient poll loop such as `sleep 60; gh ...` is no longer stopped as hung.

## Symptom
The session was stopped as hung after 35 minutes.

## When
On Linux, the session waited on a patient poll loop such as `sleep 60; gh ...`, inside an open tool call or after a turn that ended to wait for background work.

## Cause
The loop spends less than one clock tick of CPU per round, so the liveness ladder read it as unmoving.

## Fix
A new process under the session's calls now counts as movement too. A job that blocks and starts nothing is still stopped, as is a poll interval above 30 minutes.
