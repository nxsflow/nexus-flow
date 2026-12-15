# nexus-flow browser package, handover for manufakt.io (MAN-88)

Built from nxsflow/nexus-flow main at cedc55fa3d9f7f9b18667a48f3100cd3fd6c48e2 (tree 75110b41f78da85d43da014e6df9f19085a87a8f), SDK nocentraldb 0.6.0-beta.1.

Build, as the wasm32 job in ci.yml does:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

rustc 1.99.1. `nexus_flow_browser.js` is byte-identical to CI's build of the same tree; the `.wasm` differs from CI's because it embeds the build path. SHA256SUMS lists this build.
