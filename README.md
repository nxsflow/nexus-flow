# nexus-flow browser package, handover for manufakt.io (MAN-117 and MAN-118; NXS-572, NXS-540)

Built from main 775113e (#551 merged, NXS-572; contains #550, NXS-540). Main holds everything of the earlier handovers, including `handOver` (NXS-564) and every space and `spaces()` kind and name (NXS-551). Now on nocentraldb 0.6.0-beta.4.

New in this build (see the d.ts):

- `engine.recoveryCode()` resolves with the account's recovery code, for a database opened with `openPersistent` that created its account, or `null` when there is none (any more). The `RecoveryCode` has the `words` to show, a `challenge` of two positions, and `confirm([word, word])`: two matching words drop the code from the database, and `recoveryCode()` gives `null` from then on. A word that does not match rejects with `invalid` and the code stays.
- The first sync of a database that holds only its account space (`engine.sync({relayUrl, relayToken})` without `spaceId`) is tested: it connects, resolves, and afterwards another device's pairing finds the account's mailbox.
- The package docs say which opener reopens which database: `openPersistent` for the account the browser created, `openForPairing` for a pairing database; `pairThroughRelay` works on the account's own database.
- A recovery error gets its own kind in the facade; see the d.ts for the rejections.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
