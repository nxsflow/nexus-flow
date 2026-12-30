---
type: breaking
tickets: [NXS-638]
facade: breaking
---
`nxs prime` now prints the role's instructions, FACTORY and CONFIG along with GENESIS and the
goals. pm reads them from the repository's factory space once it holds a FACTORY, and every
other reader reads the `factory/` files.

## Problem
A session read only its role's name and ticket from `nxs prime`. It had to open the factory's
files itself for its instructions, FACTORY and CONFIG, and a role without a `prime` block got no
GENESIS and no goals. Nothing in `nxs prime` read the factory space that `nxs factory install`
fills.

## Use
Run `nxs prime` as before. The parts come in this order: the usage, the role, FACTORY, CONFIG,
GENESIS, the goals, the tickets and the decisions. The usage now has the `factory` module's
commands after the frame's.

Where each part comes from:
- pm reads its role, FACTORY, CONFIG and GENESIS from the factory space once that space holds a
  FACTORY, and the goals from `nxs goal list`. GENESIS comes from the repository space until it
  moves into the factory space.
- Every other reader, and every reader of a repository whose factory space holds no FACTORY yet,
  reads `factory/roles/<role>.md`, `factory/FACTORY.md`, `factory/CONFIG.md`,
  `factory/GENESIS.md` and `factory/GOALS.md` from the working tree. A coder session does this
  until pm writes copies for it.

Each text part carries `mode`, `source` (`factory_space`, `repository_space` or `files`),
`version` and, read from the files, `path`. A text whose source holds none prints `text: null`
and a line saying so, and `nxs prime` still succeeds.

The role's `prime` block takes two new keys, `factory` and `config` (`full`, `pointer` or `none`),
and `goals` also takes `outline`. A missing key now has a default: `full` for `factory`, `config`
and `genesis`, and `outline` for `goals`, which read from the files prints the pointer for now. A
role without a block, and a role that is missing or has an invalid block, gets these defaults. A
device gets the usage, the goals and the decisions.

## Migration
A script that reads `nxs prime`'s JSON changes these keys:

- `role_file` is gone. Read `role_source` (`factory_space` or `files`) and `role_version`; the
  role's instructions are in the new `role_text`.
- `role_file_error` is now `role_error`, and its code `role_file_missing` is now `role_missing`.
  `invalid_prime_block` stays.
- `genesis` and `goals` gain `source` and, with a text, `version`. `path` is there only with
  `source: "files"`. The goals' `source: "goals_md"` is now `source: "files"`.
- `factory` and `config` are new objects of the same shape, before `genesis`.
- In Markdown, "# Goals in focus" is now "# Goals", the role list's `- role_file:` line is now
  `- role_source:`, and the role's body follows the list.
- A role block without `genesis` or `goals` now prints them; write `genesis: none` or
  `goals: none` to keep a part out.

On the library seam, `SessionRole` drops `role_file` and gains `role_source`, `role_version` and
`role_text`. `RoleFileError`, `RoleFileErrorCode` and `RoleFileErrorCode::RoleFileMissing` are
now `RoleError`, `RoleErrorCode` and `RoleErrorCode::RoleMissing`. `PrimeBlock` gains `factory`
and `config`, `PrimeMode` gains `Outline`, and `PrimeBlock::default()` holds the defaults above.
`Engine::prime_rules` reads FACTORY, CONFIG and GENESIS as `nxs prime` does.
