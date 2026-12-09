# 2026-12-09 · NXS-358 · Alpha builds run on hosted runners, and verify with minisign against the key the binary carries

- Decided by: coder on NXS-358
- Why: `alpha.yml` hangs off CI through `workflow_run`, and CI runs on pull requests, so `cargo xtask runners check` counts every alpha job as reachable from one; the darwin legs therefore build on GitHub's `macos-15`, never on `vars.NXF_MACOS_RUNS_ON`. v2's `nxs` has no `verify-signature` command, so the in-pipeline gate is two halves: every built binary must contain `NXF_MINISIGN_PUBKEY` byte for byte, and `minisign -V` checks every signature against that same key. The darwin codesign and notarization steps exist behind one switch, `ALPHA_DARWIN_SIGNING`, set to `false` until the owner answers NXS-395.
- Instead of: routing the darwin legs to the self-hosted Mac with an exemption in the runners check, or adding a verify command to v2's public CLI for the pipeline's sake.
- Topics: release, alpha, ci
