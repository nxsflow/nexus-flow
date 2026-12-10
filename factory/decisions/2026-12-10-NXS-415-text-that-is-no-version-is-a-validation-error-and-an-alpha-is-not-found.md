# 2026-12-10 · NXS-415 · Text that is no version is a validation error, and an alpha is not_found

- Decided by: coder on NXS-415
- Why: The ticket gives `not_found` for an alpha and for a version without notes; `nxs release-notes` keeps that, and the message of an alpha says that notes start at a version's first beta. Text that is not `X.Y.Z`, `X.Y.Z-beta.N` or `X.Y.Z-alpha.N` (`latest`, `v0.700.0`, `0.700.0-rc.1`) is refused with `validation`, as every other command refuses a malformed argument. The screen is one line, `nexus-flow <version> (<ring>)`, above the notes; `--md` is the file as is.
- Instead of: refusing malformed text with `not_found` too, which reads as if such a version could exist.
- Topics: release-notes, cli
