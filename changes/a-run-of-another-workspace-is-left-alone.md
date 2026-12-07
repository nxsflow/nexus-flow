---
type: fix
tickets: [6j6v.4b43]
introduced: cycle
facade: none
---
On the new engine, a run commissioned under another workspace id than the one a service attends is no longer started, and the workspace owner can withdraw it.

## Symptom
When a service first attended a workspace, old runs woke up, and one could claim the shared working copy beside the workspace's own run.

## When
`run.sqlite` held runs commissioned under another workspace id, from sends made before the workspace had its origin.

## Cause
The service did not check which workspace a run was commissioned under before claiming and starting it.

## Fix
Such a run is never claimed. A run that claimed before this fix prepares no tree and starts no session, and is never parked into the shared working copy. The service log says so once, with the run and the workspace it belongs to. `nxc status` names that workspace and the way out. The way out is a plain `nxc withdraw --thread <root>` at this workspace's terminal: when the run's requester is an identity of the other workspace, the withdrawal is recorded as the workspace owner's, in the caller's own name, and nobody has to borrow the stale requester's identity.
