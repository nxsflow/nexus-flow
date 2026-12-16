# 2026-12-16 · NXS-525 · Darwin nxs is signed with the fixed identifier com.nxsflow.nxs

- Decided by: pm
- Why: nxs keeps its device keys in the macOS keychain, and NoCentralDB's fix for NXS-500 (nocentraldb #784) lets a signed update open them only while it keeps the same code-signing identifier and team. Without `codesign -i` the identifier comes from the file name, so it could change silently. `release.yml` and `alpha.yml` therefore sign nxs with `-i com.nxsflow.nxs`, and `.github/scripts/codesign-identifier.sh` fails the signing step before notarization when the signature carries any other identifier; `xtask/src/darwin_signing_workflow_tests.rs` holds both. The identifier must never change: a release signed with another one would no longer open the keys every earlier release stored, and each user would lose their device keys on that update. A further darwin binary gets its own fixed identifier under `com.nxsflow.`, recorded the same way.
- Instead of: leaving the identifier to the file name, or one identifier per channel (alpha, beta, stable), which would keep the keys of one channel from the next.
- Topics: release, macos, keychain
