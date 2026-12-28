# 2026-12-28 · NXS-636 · The defaults are installed into the factory space, and `factory/` stays until `nxs prime` reads the space

- Decided by: coder on NXS-636, agreed by pm for the fallback's conditions and the scope calls
- Why: RFC 0013 moves the rules into the factory space, and `nxs factory install [--update]` writes the shipped defaults there with RFC 0006's states. How it does so, where the RFC leaves it open:
  - `Engine::factory_install(&self, repository: Option<&Path>, update)` is a method on an opened engine. With a repository it also writes the merge gate's workflow to `.github/workflows/merge-gate.yml`, the one shipped part that stays a file because the forge runs only files. The browser passes none.
  - The merge gate's rules and schema are stored as one fenced code block (`toml`, `json`), so a rich-text body holds them unchanged. The install compares the code inside the fence with the shipped file.
  - The core refuses an anchored edit of a body that holds a Markdown table (CONFIG's; NoCentralDB NOC-1052), and refuses HTML too. A body with an HTML comment cannot be written at all (NOC-1053). As an interim, agreed by pm on three conditions, such a text is written whole:
    1. only when the core refuses the edit with `AnchorInsideMarkup` or `EditNotSupported`, never as a general path;
    2. its object is deleted and created anew in the same transaction as the factoryChange that records it. Every lookup finds the part by its index (`byPart`, `byName`), never by a stored object id;
    3. when two devices change such a text at once, the change that lost shows in the history (`gap` on the newest change, and the text as no newest change records it), never silently. `factory_concurrent_table.rs` holds this.
    The history stays whole, because it lives in the changes. The fallback goes once NoCentralDB fixes NOC-1052 and NOC-1053.
  - No factory text holds HTML: NoCentralDB keeps it out of rich text on purpose (NOC-588), and NOC-1053 stays a clear error. `propose`, `edit` and the install refuse a text that holds any, as CommonMark reads it, with `factory_text_has_html` and the first line that holds it, before anything is written, and never strip it. The import (NXS-639) refuses it the same way. The one exception is GENESIS's owner-rules mark, which the body holds as a node of its own (NOC-903). No shipped default holds HTML.
  - GENESIS stays with `nxs genesis create`: the install writes the factory's parts only.
  - `nxs init` runs the install after it creates the factory space, and still writes the files under `factory/`, since `nxs prime` and the role files still read them. A later ticket drops them once prime reads the space.
- Instead of: replacing the factory's file install outright, which would leave `nxs prime` and `nxs member add` without the files they read today; storing the rules and schema as bare text, which the rich-text body escapes; refusing to install a CONFIG with a table.
- Topics: factory
