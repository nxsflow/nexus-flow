# 2026-12-08 · NXS-314 · An unknown relation reads as blocked and pm copies every named request

- Decided by: Carsten (option A)
- Why: a ticket stores only its request's id, and whether it waits or serves depends on the request's `to`. A reader that resolves neither the request nor a copy reads `key`, `relation` and `status` as `null` and the ticket as blocked, which keeps "errs on the side of waiting"; pm copies every request a session's tickets name into its ad-hoc space, so a role session sees its own serving ticket as serving (NXS-165). Written into RFC 0009 and RFC 0002.
- Instead of: storing `relation` and `key` on the ticket when linking, which go stale when the request's `to` is edited; counting an unknown relation as serving, which shows a waiting ticket as ready.
- Topics: requests, readiness, ad-hoc-spaces
