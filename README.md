# nexus-flow browser package, handover for manufakt.io (MAN-118: the hand-off to nxs; NXS-564)

Built from main 2e0d10f (#549 merged, NXS-564). Main already holds everything of the earlier handovers, including every space and `spaces()` kind and name (NXS-551). Still nocentraldb 0.6.0-beta.3; the move to beta.4 comes with NXS-540.

New in this build (see the d.ts):

- `handOver` sends the browser's invitation to the waiting `nxs` on its loopback port (`POST /pair`), so the page does not leave. It is the step RFC 0012 calls leg 2 for join=browser and join=both.
- It answers with the loopback's status: 200 paired, 400 refused, 502 pairing failed. It rejects with `loopback-blocked` when the browser blocked the request or the person denied the permission: open the fallback tab then.

Not in this build yet: the recovery-code call and the tested first sync of an account-only database (NXS-572, in progress).

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
