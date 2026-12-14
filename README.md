# nexus-flow-browser, handover build

This branch only hands the built browser package of nexus-flow (`crates/browser`) to manufakt.io until nexus-flow publishes it on npm with its releases. It is never merged, and it is deleted once the package ships on npm.

- Source commit: ce5c48adc4fcfdbfd13366d4c6a2ac97a50b2d80 (nxsflow/nexus-flow)
- Built with rustc 1.99.1, clang 18.1.3, wasm-bindgen-cli 0.2.130, as ci.yml's wasm32 job does:

```
CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" \
  cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir target/browser-pkg \
  target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm
node crates/browser/smoke.mjs target/browser-pkg
```

The wasm is not bit-reproducible across machines, so its sha256 differs from the CI artifact of the same commit; the JavaScript matches. `SHA256SUMS` holds the hashes of the files on this branch.

Load it in a module worker: `import init, { openInMemory } from "./nexus_flow_browser.js"; await init();`
