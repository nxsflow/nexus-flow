# 2026-12-14 · NXS-458 · pm's wait on its pairing request runs on a thread with a Tokio runtime of its own

- Decided by: coder on NXS-458
- Why: the SDK's `PairingRequest::completed` reads Tokio's timers and panics outside a Tokio runtime, while `nxs` runs the seam's futures on its own thread without one, and an app may run them on any executor. So the store moves the open request to a thread of its own that runs a current-thread runtime with timers, and hands the outcome back through a channel that any executor can await. `tokio` becomes a native dependency of the store, at the version the lockfile already resolves through the SDK (1.54.1), with `rt`, `time`, `sync` and `macros`. `Engine::request_pairing` exists on native targets only: the browser build (wasm32) runs no pm session.
- Instead of: giving `nxs` a Tokio runtime for every command, which only this one needs; asking every caller of the seam to run the handle inside a runtime, which would panic for one that does not.
- Topics: pairing, sessions, sdk, dependencies
