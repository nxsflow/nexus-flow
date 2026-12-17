# nexus-flow browser package, handover for manufakt.io (MAN-107: every space; NXS-551)

Built from main ec89c2c (#544 merged, NXS-551). Main already holds everything of the earlier handovers: the pairing calls (NXS-535), the board fields (NXS-526), the `next` order and `rank` (NXS-547), and nocentraldb 0.6.0-beta.3.

New in this build (see the d.ts):

- One engine syncs and reads every space its database holds.
- `sync()` without `spaceId` waits for every space the relay names. `sync({spaceId, ...})` keeps its shape.
- `tickets(spaceId)` reads any space. It still takes a space-id string.
- `onChange` fires once per changed space.
- `spaces()` gains `kind` and `name`. Show only ticket spaces as projects; the account space and coordination spaces are not projects. The name comes from a held coordination space's repository record.

Known limit (NXS-568): `sync()` without `spaceId` waits on a space that never opens until the page stops it. Until that is fixed, pass a timeout or sync the spaces you show one by one.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
