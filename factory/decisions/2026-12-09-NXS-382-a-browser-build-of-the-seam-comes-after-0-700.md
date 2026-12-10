# 2026-12-09 · NXS-382 · A browser build of the seam is in scope, and comes after 0.700

- Decided by: Carsten (on NXS-382, 2026-12-09)
- Why: manufakt.io's web app treats the browser as the device and keeps content and keys off its servers, so it needs v2's seam running in the browser (`wasm32-unknown-unknown` on NoCentralDB's browser backend), with `Engine::open_space`, the reads of RFC 0007 and the account calls it named. It is built only after 0.700 is released, so 0.700 goes live as fast as possible. The work starts with a spike (NXS-397) and is cut from its report (NXS-398).
- Instead of: building it before 0.700; reaching the seam from the browser some other way.
- Topics: release, manufakt
