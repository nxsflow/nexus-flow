# nexus-flow browser package, handover for manufakt.io (MAN-94 step 2)

Built from nxsflow/nexus-flow main at 78c2b965e7790c8048c2c8f0860cb63cc5119af9 (tree 6d8b0cd07f98cb7d543e3de3cf1fab179d36ca1e), SDK nocentraldb 0.6.0-beta.2. Carries `openPersistent(name)` (NXS-522, #525) and `engine.spaces()`.

Build, as the wasm32 job in ci.yml does:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

rustc 1.99.1. `nexus_flow_browser.js` is byte-identical to CI's build of the same commit (run 49701200838); the `.wasm` differs from CI's because it embeds the build path. SHA256SUMS lists this build. On npm this arrives with 0.702.0-beta.1 (dist-tag `beta`).
