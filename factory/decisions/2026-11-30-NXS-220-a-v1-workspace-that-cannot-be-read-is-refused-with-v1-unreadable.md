# 2026-11-30 · NXS-220 · A v1 workspace that exists but cannot be read is refused with v1_unreadable

- Decided by: Carsten (on NXS-220, 2026-11-30)
- Why: every refusal of `nxs migrate` stays machine-readable, as RFC 0008's other codes are; the message names the file and the cause, never the file's contents, and nothing is changed.
- Instead of: showing an I/O error, a broken TOML file or a damaged SQLite database as a generic error without a code.
- Topics: migration, error-codes, cli
