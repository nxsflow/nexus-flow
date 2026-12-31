# 2026-12-30 · NXS-639 · pm writes a session's copies when it adds the session, under the same guard as a refresh

- Decided by: pm, with the coder on NXS-639
- Supersedes: 2026-12-30-NXS-639-a-refresh-of-the-copies-refuses-while-the-checkout-s-factory-files-differ-from-the-space.md
- Why: a session stops reading its `factory/` files as soon as its space holds a copy of FACTORY (NXS-638). Until `nxs factory import` has run, a repository's factory space holds the shipped defaults, and copying them would switch the sessions from the team's files to rules nobody chose. Once the import has run, a session pm adds should read the team's rules from its first prime, without a separate `--refresh`. So:
  - `nxs member add` writes the new session's copies once it has created the role's ad-hoc space, as `--refresh` writes them, and prints them under `copies.written`.
  - Both refuse with `factory_files_differ` while the checkout's `factory/` folder holds, for a text they would copy, a file that is missing or differs from the space's text. Tables count as equal when only their padding differs. `--refresh --ignore-files` copies all the same; `member add` has no such flag.
  - A copy that fails at `member add` doesn't fail the add: the session is added and its space created, and `copies` holds the error and `run: "nxs factory copies --refresh"`. The session reads its files until then.
  - All of one space's copies are written in one write, so a session never holds a copy of FACTORY without the rest.
  - A text the factory space doesn't hold, such as a GENESIS nobody wrote, gets no copy, and the session reports it missing.
  - A session that holds copies proposes against its copy's version (NXS-637), and only for a text it holds a copy of. A proposal without a base would conflict at every accept, and the session can't tell whether a text it holds no copy of exists.
- Instead of: refusing the add when the copies can't be written, which would block adding a session over a checkout that is only behind; copying at every space creation without the guard, which would switch the sessions on the first `nxs session start` after an upgrade; comparing the files byte for byte, which every padded table would fail.
- Topics: factory, sessions
