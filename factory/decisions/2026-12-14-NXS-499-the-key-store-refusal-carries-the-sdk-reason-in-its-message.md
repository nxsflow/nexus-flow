# 2026-12-14 · NXS-499 · The key store refusal carries the SDK's reason in its message

- Decided by: coder on NXS-499
- Why: the reason a key store refused is what a person needs to fix it; `InitError::KeyStoreUnavailable` becomes `{ reason }` with NoCentralDB's message minus its `key_file` advice (a device has no key file), and the CLI prints it first in `msg`, keeping the kind `no_key_store`. A separate `reason` key in the error object was not added, since the owner declined extra fields on RFC 0001's error object (RFC 0008, NXS-394).
- Instead of: a new variant beside the unit one, which breaks an exhaustive match just as much; a `reason` key in `--json`'s error object.
- Topics: errors, facade
