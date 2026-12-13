---
type: internal
tickets: [NXS-398]
facade: changed
---
`nexus-flow-facade` builds for `wasm32-unknown-unknown`, the first step of the seam's browser build for manufakt.io's web app, and a CI job keeps it building. On wasm32 the store reads the time from the browser's clock and a sync wait sleeps on a timer that leaves the thread to the event loop; the move from v1 (`Engine::migrate` and `Error::Migrate`) exists only natively. Nothing changes natively. The seam cannot open a space in a browser yet: that comes with the browser open.
