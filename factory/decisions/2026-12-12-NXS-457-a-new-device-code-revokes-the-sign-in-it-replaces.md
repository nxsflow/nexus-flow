# 2026-12-12 · NXS-457 · A new nxs sign-in --device revokes the sign-in it replaces, and says so in previous_revoked

- Decided by: pm
- Why: a sign-in that `sign-in.keys` held and a new code replaces would otherwise live at the broker until its 12-hour cap; revoking its refresh token (RFC 7009) frees its slot at once, as the owner's rule on revocation has it. The new code is asked for first, then the old refresh token is revoked best effort, then the file is replaced, so a broker that refuses the new code costs no sign-in. `previous_revoked` is always printed: `true` when the broker took the revocation, `false` when it did not or could not be reached, `null` when the file held no sign-in (a code that only waits is none). Written into RFC 0011, "Where the tokens live".
- Instead of: replacing the file without revoking; failing the new code when the revocation fails; leaving `previous_revoked` out when there is nothing to revoke.
- Topics: manufaktio, sessions
