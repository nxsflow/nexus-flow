# 2026-12-07 · NXS-350 · An alpha is a GitHub prerelease with the binaries only

- Decided by: Carsten
- Why: Every merge to `main` that ships something becomes `vX.Y.Z-alpha.N`. It is published as a GitHub prerelease with the archives, and on no S3 channel and no npm dist-tag, so `nxs self-update` and `install.sh` never serve an alpha.
- Instead of: also publishing npm `@nexus-flow/mcp` under the dist-tag `alpha`, as NoCentralDB does.
- Topics: release, alpha
