# 2026-12-28 · NXS-636 · The defaults are installed into the factory space, and `factory/` stays until `nxs prime` reads the space

- Decided by: coder on NXS-636, told to pm
- Why: RFC 0013 moves the rules into the factory space, and `nxs factory install [--update]` writes the shipped defaults there with RFC 0006's states. How it does so, where the RFC leaves it open:
  - `Engine::factory_install(&self, repository: Option<&Path>, update)` is a method on an opened engine. With a repository it also writes the merge gate's workflow to `.github/workflows/merge-gate.yml`, the one shipped part that stays a file because the forge runs only files. The browser passes none.
  - The merge gate's rules and schema are stored as one fenced code block (`toml`, `json`), so a rich-text body holds them unchanged. The install compares the code inside the fence with the shipped file.
  - The core refuses an anchored edit of a body that holds a Markdown table (CONFIG's), and refuses HTML too. Such a text is written whole: its object is deleted and created anew, in the same transaction as the factoryChange that records it. Its history stays whole, because the history lives in the changes.
  - GENESIS stays with `nxs genesis create`: the install writes the factory's parts only.
  - `nxs init` runs the install after it creates the factory space, and still writes the files under `factory/`, since `nxs prime` and the role files still read them. A later ticket drops them once prime reads the space.
- Instead of: replacing the factory's file install outright, which would leave `nxs prime` and `nxs member add` without the files they read today; storing the rules and schema as bare text, which the rich-text body escapes; refusing to install a CONFIG with a table.
- Topics: factory
