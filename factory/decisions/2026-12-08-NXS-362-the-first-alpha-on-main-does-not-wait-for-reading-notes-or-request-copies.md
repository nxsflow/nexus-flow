# 2026-12-08 · NXS-362 · The first alpha on main does not wait for reading notes or request copies

- Decided by: Carsten ("ja", asked by pm)
- Why: 0.700.0-alpha.1 goes to main without reading notes (NXS-156) and without request copies in a role session's ad-hoc space (NXS-165, NXS-166); neither is a precondition of the cut-over, and waiting for them adds about four tickets in series. NXS-194 no longer waits for NXS-156 or NXS-166. Until NXS-165 lands, a role session that cannot see the request its ticket names reads that ticket as blocked (NXS-314), even where it serves; pm hands such tickets out knowing it.
- Instead of: the cut-over after every feature of RFC 0007 and RFC 0009 is built.
- Topics: release, cut-over, alpha
