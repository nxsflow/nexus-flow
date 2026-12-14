---
type: feature
tickets: [NXS-496]
facade: none
---
The browser package is published to npm as `@nexus-flow/browser` with every beta and stable, from 0.701.0-beta.1 on, so a web app installs it like any other package instead of building it from the repository.

## Problem
A web app that wanted nexus-flow in the browser had to build `crates/browser` itself with Rust, the wasm32 target and wasm-bindgen, or take the package from a CI run of a pinned commit.

## Use
Install a beta with `npm install @nexus-flow/browser@beta`, or the latest stable with `npm install @nexus-flow/browser`; the package's version is the release's, such as `0.701.0-beta.1`. It is the `wasm-bindgen --target web` output of `nexus-flow-browser`: `import init, { openInMemory } from "@nexus-flow/browser"`, then `await init()` in the Dedicated Worker before `openInMemory()`. Its `SHA256SUMS` holds the sha256 of every file of code and types, so `sha256sum -c SHA256SUMS` in the installed package checks them. The package carries npm provenance, which ties it to the release.yml run that built it.
