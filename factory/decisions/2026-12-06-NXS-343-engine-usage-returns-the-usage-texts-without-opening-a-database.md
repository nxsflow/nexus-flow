# 2026-12-06 · NXS-343 · Engine::usage returns the usage texts without opening a database

- Decided by: Carsten, on NXS-343, comment of 2026-12-06 20:38 UTC, option (a), as pm recommended
- Why: RFC 0003, "The library seam", named no symbol for the usage part of `nxs prime`, and every `nxs` verb has a counterpart on the seam. `Engine::usage() -> &'static [ModuleUsage]`, with `ModuleUsage { module, text }` as `&'static str`, returns the four module texts compiled into the library, in RFC 0003's order; it opens no database and depends on no member, so an app can show them before anyone signs in or syncs, as `nxs prime` prints them, and `nxs prime` reads them through it.
- Instead of: a method on an open engine, which needs a member opened although the text depends on none; no seam symbol, with the texts in the `nxs` binary only
- Topics: prime, seam
