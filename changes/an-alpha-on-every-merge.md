---
type: feature
tickets: [NXS-358]
---
Every merge to `main` that ships something becomes an alpha: a GitHub prerelease `vX.Y.Z-alpha.N` with the `nxs` binary for the four platforms.

## Problem
Between two betas there was no build of `main` to try: a change was only available once a beta was cut.

## Use
Open the prerelease `vX.Y.Z-alpha.N` on the repository's GitHub releases page and download `nxf_<version>_<platform>.tar.gz` for your platform, with its `.sha256` and its minisign `.minisig`. Its notes list every change since the previous alpha. An alpha is on no update channel: `nxs self-update` and install.sh never offer one, and a beta or stable install stays where it is.
