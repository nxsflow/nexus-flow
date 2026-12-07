---
type: fix
tickets: [6j6v.2kvn]
introduced: cycle
facade: changed
---
A session on the new engine now runs the `nxc`, `nxf` and `nxm` of the very binary its background service runs.

## Symptom
A session of a development service ran the installed `nxc`, another version than its service's.

## When
The background service was a development service, or a named development instance.

## Cause
The session found `nxc` on its PATH, where the installed one came first, and a named development instance was not passed on to its sessions.

## Fix
The directory of the service's binary comes first on the session's PATH, and a named development instance now reaches its sessions as `NXS_SERVICE_INSTANCE`, so they read that instance's personas and registry. The installed service is unchanged: its `nxc` is the one it already found. `nexus-chat` gains `v2_bridge::service_layout_for` and `v2_bridge::session_tools_dir`.
