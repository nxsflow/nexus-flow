# 2026-12-12 · NXS-398 · The store reads the time through a clock of its own

- Decided by: coder on NXS-398 (with pm)
- Why: `SystemTime::now` and `Instant::now` panic on wasm32-unknown-unknown, and the reads reach them, so every wall-clock read, every deadline of a sync wait and the sleep between its polls go through `crate::clock` in the store. Natively it is `SystemTime`, `std::time::Instant` and a sleep of the thread, as before; on wasm32 it is the global's `Date.now()`, `performance.now()` and `setTimeout` through js-sys, wasm-bindgen and wasm-bindgen-futures at the versions the SDK pins for wasm32, as the SDK's own sync timers are. One module, so the source can be swapped if NoCentralDB exports a wasm-safe `Timestamp::now`.
- Instead of: waiting for NoCentralDB to export its clock; jiff's `js` feature, which covers `Timestamp::now` but not `Instant` or the sleep.
- Topics: store, sync, manufakt
