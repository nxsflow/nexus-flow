# nexus-flow browser package, handover for manufakt.io (MAN-117 and MAN-118; NXS-579, NXS-572)

Built from main 558b26a (#554 merged, NXS-579). Main holds everything of the earlier handovers, including `recoveryCode()` and the first sync of an account-only database (NXS-572), `handOver` (NXS-564) and every space and `spaces()` kind and name (NXS-551). On nocentraldb 0.6.0-beta.4.

New in this build (see the d.ts), the answer to MAN-117 (option c, one opener):

- `openPersistent(name)` reopens every database the browser holds: the account the browser created or recovered, and a pairing database, paired or still waiting.
- `openForPairing(name)` on a database that created or recovered its account rejects with `not-for-pairing`, and nothing in that database changes. Breaking for the facade: a page that reopened such a database with `openForPairing` switches to `openPersistent`.
- A browser-created account gets its account space lazily: at the first space it creates or at the first pairing, not at sign-up.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
