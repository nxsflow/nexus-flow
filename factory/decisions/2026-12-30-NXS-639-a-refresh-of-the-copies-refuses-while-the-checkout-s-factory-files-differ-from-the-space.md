# 2026-12-30 · NXS-639 · A refresh of the copies refuses while the checkout's factory files differ from the space

- Decided by: pm, with the coder on NXS-639
- Why: a session stops reading its `factory/` files as soon as its space holds a copy of FACTORY (NXS-638). Until `nxs factory import` has run, a repository's factory space holds the shipped defaults. A refresh, or a refresh written when pm creates a role's space, would switch the sessions from the team's files to the defaults without anyone deciding it. So:
  - `nxs factory copies --refresh` refuses with `factory_files_differ` while the checkout's `factory/` folder holds, for a text it would copy, a file that is missing or differs from the space's text. Tables count as equal when only their padding differs. `--ignore-files` copies all the same.
  - `--refresh` is the only writer of copies for now. No copy is written when pm creates a role's space; that hook comes after the import.
  - All of one space's copies are written in one write, so a session never holds a copy of FACTORY without the rest.
  - A text the factory space doesn't hold, such as a GENESIS nobody wrote, gets no copy, and the session reports it missing.
  - A session that holds copies proposes against its copy's version (NXS-637), and only for a text it holds a copy of. A proposal without a base would conflict at every accept, and the session can't tell whether a text it holds no copy of exists.
- Instead of: copying at every space creation, which would switch the sessions on the first `nxs session start` after an upgrade; comparing the files byte for byte, which every padded table would fail.
- Topics: factory, sessions
