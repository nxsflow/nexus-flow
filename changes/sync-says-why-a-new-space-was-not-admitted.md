---
type: fix
tickets: [NXS-502]
introduced: 0.700.0-beta.1
facade: breaking
---
When manufakt.io's relay does not admit a new space, `nxs sync` now says why, records how its own
call for an admission ended, and admits the space on a later sync once an admission can be had.

## Symptom
The first `nxs sync` of a new repository space to manufakt.io's relay failed with `refused` and
`not_allowed`, and nothing said why. The space stayed refused on every later sync.

## When
A device or a session signed in to manufakt.io synced a space the relay did not know yet, and the
admission `nxs` asks manufakt.io's backend for could not be had, was not an admission, or the
relay did not take it.

## Cause
`nxs` reported every failed admission call as the same error without its reason, and NoCentralDB
0.5.0-beta.2 dropped why the admission failed and never pushed the space again.

## Fix
`nxs` now builds on NoCentralDB 0.6.0-beta.1, which records why a new space was not admitted and
tries again on each new connection, so a space refused before is admitted by the next `nxs sync`
once the backend gives an admission. A refused sync's message names the code and what it means,
such as "first with admission_failed (no admission could be had for the new space)", and how the
sync's call of `relayApi.admission` ended, such as "manufakt.io's relayApi.admission answered 503
Unavailable". `nxs sync --status` shows that last call in its markdown and on its screen, such as
"manufakt.io's relayApi.admission last answered 503 Unavailable"; its JSON is unchanged. `nxs`
keeps it in `admission.toml` beside `device.toml` (or a session's `member.toml`), never with the
account's identity or the admission's text, and leaves both settings files as an older `nxs` reads
them. For an embedder of `nexus-flow-facade`, `SyncStatus` has a new field `admission`,
`Admission` and `AdmissionOutcome` are new, and so are `record_admission` and
`record_session_admission`.
