# 2026-12-12 · NXS-442, NXS-456 · One ad-hoc space per role, and member remove keeps the space it empties

- Decided by: Carsten (2026-12-12, deciding RFC 0011 on NXS-442, "One ad-hoc space per role")
- Why: manufakt.io's relay lets the person's identity create 50 spaces in all, for good (NEX-111, MAN-44), and one ad-hoc space per role session spends about 150 a month on a repository run on agents. pm keeps one ad-hoc space per role in its repository, and the device one for pm; pm creates a role's space only for the repository's first session of that role, and every later session of the role reuses it, its role record keyed by its member id. `nxs member remove` keeps an ad-hoc space it leaves with no member but its admin, for the next session of that role. Written into RFC 0001 by NXS-456.
- Instead of: one ad-hoc space per session, which `nxs member remove` deleted once emptied (NXS-372, built as a soft delete by NXS-374); an ad-hoc space per working copy.
- Topics: sessions, members, ad-hoc-spaces
- Supersedes: 2026-12-08-NXS-372-member-remove-deletes-the-ad-hoc-space-it-empties.md, 2026-12-09-NXS-374-member-remove-deletes-the-ad-hoc-space-it-empties-as-a-soft-delete.md
