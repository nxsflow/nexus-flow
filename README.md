# nexus-flow browser package, handover for manufakt.io (MAN-94, board fields)

Built from nxsflow/nexus-flow PR #528 (NXS-526) at head 428943a5557e1839c656cf4484122b7543e9088f (tree c458bf4950addf9f7e7f6b4ed0884307c4ee251a), on top of main 78c2b96, SDK nocentraldb 0.6.0-beta.2. Carries `openPersistent(name)`, `engine.spaces()`, and `tickets()` with every field a board shows (see `TicketItem` in the d.ts). Not merged yet: the shape can still change in review.

Build, as the wasm32 job in ci.yml does:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

rustc 1.99.1. The `.wasm` differs from CI's because it embeds the build path. SHA256SUMS lists this build. On npm this arrives with 0.702.0-beta.1 (dist-tag `beta`).
