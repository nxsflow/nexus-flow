# 2026-12-16 · NXS-536 · A release build carries its mark from set-version, in the build checkout's cargo config

- Decided by: coder on NXS-536
- Why: RFC 0012 has released builds keep to their ring and a build from source offer both stages, which the version alone cannot tell apart; `cargo xtask set-version`, which only the alpha and release workflows run, already writes the build checkout, so it also writes `[env] NXS_RELEASED = "<version>"` into `.cargo/config.toml`, which `nxs` reads at build time with `option_env!`, and no workflow changes.
- Instead of: a variable set in each workflow's build step, which touches `.github/` in every release workflow; a build script reading a marker file, which adds a build script for one value.
- Topics: release, sync, rfc
