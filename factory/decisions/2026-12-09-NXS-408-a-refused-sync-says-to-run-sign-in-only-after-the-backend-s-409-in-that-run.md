# 2026-12-09 · NXS-408 · A refused sync says to run nxs sign-in only after the backend's 409 in that run

- Decided by: coder on NXS-408
- Why: the SDK drops what an admission function fails with and reports the genesis as refused with the relay's `not_allowed`, so the seam cannot tell a 409 `RelayAdmissionOtherIdentity` from a backend that was down. `nxs`'s relay token remembers a 409 of that name from `relayApi.admission`, and `nxs sync` then adds to its `refused` message that manufakt.io knows another account of the person and to run `nxs sign-in`. The error kind stays `refused`, as RFC 0001 names it, and a refusal without that 409 keeps its message.
- Instead of: a new error code for the case, which RFC 0001 does not name; recording the 409 in `device.toml` for `nxs sync --status`, which reports from the relay's refusals alone.
- Topics: sync, manufaktio, cli
