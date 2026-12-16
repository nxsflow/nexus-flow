# nexus-flow browser package, handover for manufakt.io (MAN-99, first pairing calls; board fields kept)

A local combination, for manufakt.io's work on /connect before the PRs merge:

- the first slice of NXS-535, commit f6d0bba7cdcb88555fd7cdcce4d7503589c2339b on `carstenkoch/nxs-535-browser-package-pairing-calls-for-the`;
- PR #528 (NXS-526, board fields) at head 428943a5557e1839c656cf4484122b7543e9088f, merged in so the board does not lose its fields. The only conflict was the facade import list.

Built on main f95f035's base, SDK nocentraldb 0.6.0-beta.2. Neither PR is merged, so the shape can still change in review.

New in this build (see the d.ts):

- `openForPairing(name)`: an OPFS database under its own name, with no account until it is paired.
- `engine.identity()`: the account identity, `null` before pairing.
- `engine.waitForPairing({ identity, relayUrl, relayToken })`, returning a `PairingWait` with `invitation`, `until` (RFC 3339), `completed()` and `withdraw()`.
- New error kinds: `not-allowed`, `pairing-expired`, `pairing-declined`, `no-mailbox`, `invalid`, `invalid-certificate`.

Still to come in NXS-535: `requestPairing` / `pairingRequests` (the words path), and `pairThroughRelay`.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

The `.wasm` embeds the build path. SHA256SUMS lists this build.
