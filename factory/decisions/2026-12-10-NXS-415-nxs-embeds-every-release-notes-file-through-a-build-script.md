# 2026-12-10 · NXS-415 · nxs embeds every release-notes file through a build script

- Decided by: coder on NXS-415
- Why: `Engine::release_notes` reads the notes `crates/facade/build.rs` embeds: every `release-notes/X.Y.Z.md` at the repository root, as `(X.Y.Z, text)`, rebuilt when the folder changes. A new version's notes, written by `cargo xtask draft-notes` (NXS-359), reach the next build without a code change, so the release cut (NXS-360) never edits Rust. A stable `X.Y.Z` and every `X.Y.Z-beta.N` read `X.Y.Z.md`, the one file from a version's first beta to its stable; the ring follows the version. A test holds the embedded notes equal to the folder.
- Instead of: a hand-written `include_str!` table like the factory's shipped defaults (`install/embedded.rs`), which every release would have to extend, or checking a beta against `release-notes/index.json`, which lists a beta only once it is published, after the build that carries its notes.
- Topics: release-notes, release, cli
