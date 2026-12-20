# nexus-flow browser package, handover for manufakt.io (MAN-117 and MAN-118; NXS-586, NXS-579, NXS-572)

Built from main fc208c2 (#560 merged, NXS-586). Main holds everything of the earlier handovers, including `openPersistent`/`openForPairing` as of NXS-579, `recoveryCode()` and the first sync of an account-only database (NXS-572), `handOver` (NXS-564) and every space and `spaces()` kind and name (NXS-551). On nocentraldb 0.6.0-beta.4.

New in this build (see the d.ts), the rest of MAN-117:

- `exists(name): Promise<DatabaseKind | null>`, with `DatabaseKind = "account" | "paired" | "waiting"`. It tells what the browser holds under a name and creates, opens for writing and changes nothing. `null` means nothing lies under the name. It answers correctly while an engine of the same worker holds the name open, and that engine keeps working.
- Which opener to call (manufakt.io's rule): `"account"` → `openPersistent`; `"paired"`/`"waiting"` → `openForPairing`; `null` depends on the step: the board shows "not a device", join=browser calls `openForPairing`, and only "create an account" calls `openPersistent`.
- The doc of `openForPairing` now says what it does: on an existing pairing database it reopens it as it is.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
