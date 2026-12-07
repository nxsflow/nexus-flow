# 2026-12-07 · NXS-344 · SessionRole carries the role file's prime block and role_file_error

- Decided by: Carsten, on NXS-344, comment of 2026-12-07 11:53 UTC, option (a), as pm recommended
- Why: RFC 0003, "The library seam", named no symbol or field for the role file's `prime` block or for `role_file_error`, and only the engine knows the checkout's root the file lies under. `Engine::session_role()` reads the file once, together with the role, and `SessionRole` gains `prime: Option<PrimeBlock>` (`tickets: Option<PrimeTickets>`, `Next { limit }` or `Own`, and `topics`) and `role_file_error: Option<RoleFileError>` (`code`, `message`); `nxs prime` passes the block's topics to `Engine::rules_in_force`, and NXS-345 reads `prime.tickets` from the same block.
- Instead of: `role_file_error` on `SessionRole` and a new `Engine::prime_block()` that reads the file a second time; nothing on the seam, with `nxs` reading the file itself through a new symbol that names the checkout's root
- Topics: prime, seam, roles
