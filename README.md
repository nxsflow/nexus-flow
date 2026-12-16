# nexus-flow browser package, handover for manufakt.io (MAN-104: the board in `next` order; pairing calls kept)

Built from NXS-547 (draft PR #540) at head 3a986d0c7a3838cc4b83784d6b4428f15b511e56, on main d165d18. That main already holds the pairing calls (NXS-535, #531), the board fields (NXS-526, #528) and nocentraldb 0.6.0-beta.3 (NXS-525, #533). #540 is not merged yet, so the shape can still change in review.

New in this build (see the d.ts):

- `tickets()` lists each project's tickets, and the tickets of no epic, in the `next` order, as `nxs ticket list --sort rank` gives it. The keys are, in this order: status (in_progress, then open, then closed); the position of the goal in focus (no goal last); priority (P0 first, unset after P4); type (epic, bug, question, decision, feature, chore); due date (soonest first, unset last); then the key.
- Each item carries `rank`: its position in that order across the whole space, 0 first, epics included. Sort lanes across projects by `rank` and derive nothing yourself.
- The order is plain rank. It does not include `nxs ticket next`'s tiers (claimed tickets that can be closed first, claimed epics followed by their open children), which exist only for the next lane's tickets (decision on #540).

Everything from the earlier handover is unchanged: `openForPairing`, `identity`, `waitForPairing`, `requestPairing`, `pairingRequests`, `pairThroughRelay` and their error kinds.

Build:

    CC_wasm32_unknown_unknown=clang RUSTFLAGS="-D warnings" cargo build --locked --release -p nexus-flow-browser --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir target/browser-pkg target/wasm32-unknown-unknown/release/nexus_flow_browser.wasm   # 0.2.130
    node crates/browser/smoke.mjs target/browser-pkg   # browser package smoke test: ok

SHA-256 in SHA256SUMS.
