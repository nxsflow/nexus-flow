# 2026-12-03 · NXS-317 · Sync reopens a database the SDK leaves counting confirmed changes

- Decided by: pm, on coder's recommendation
- Why: NoCentralDB's SDK can count changes as unconfirmed that the relay confirmed, on a database opened while another handle of the same files syncs, and nothing on that open corrects it (NXS-320). `sync::wait` opens the database again once it has been connected with nothing behind and the same count unconfirmed for 2 s, which a push the relay answers never takes. A stop-gap, removed with NXS-320's fix; `crates/store/tests/sync_stale_count.rs` pins the SDK's behaviour and fails once a pin move fixes it.
- Instead of: waiting for a NoCentralDB release with the fix while `nxs sync` times out, or retrying a timed-out sync in the callers.
- Topics: sync, nocentraldb, store
