# 2026-12-14 · NXS-459 · nxs member requests lists once the sync caught up, and waits up to a second more for the mailbox

- Decided by: coder on NXS-459
- Why: RFC 0001 has the list wait until the device's sync has caught up, but the requests come through the account's mailbox, which the SDK starts following when `PairingRequests::subscribe` is held and whose confirmation it does not report. So `Engine::pairing_requests` subscribes first, waits for the sync (`nxs member requests` bounds it at 30 seconds, and a sync that does not catch up fails as `nxs sync` does), then waits up to one second for the first request to arrive before it lists. The store's test helper waits for a request's outcome on a Tokio runtime of its own, since the SDK's wait reads Tokio's timers; tokio is an optional dependency of the store behind `test-support`, pinned at the lockfile's version.
- Instead of: listing as soon as the sync caught up, which can miss a request the relay sends a moment later; a `--timeout` flag the RFC does not name.
- Topics: pairing, cli, sync
