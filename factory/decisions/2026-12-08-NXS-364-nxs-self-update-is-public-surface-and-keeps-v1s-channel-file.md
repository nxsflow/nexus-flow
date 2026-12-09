# 2026-12-08 · NXS-364 · Nxs self-update is public surface and keeps v1's channel file

- Decided by: Carsten ("Ich stimme den Empfehlungen zu.")
- Why: v2's `nxs self-update` (kept by NXS-350) keeps the update channel in `~/.config/nxf/config.toml`, as v1 does, so a beta user stays on beta after the move and nothing is migrated; and RFC 0001 names it among its public surfaces, with v1's flags, JSON keys and the variables `NXF_BASE_URL` and `NXF_CONFIG_DIR`. Written into RFC 0001 and RFC 0008.
- Instead of: a new place under v2's config, which `nxs migrate` would have to carry over; leaving the command outside the documented surface.
- Topics: release, self-update, migration
