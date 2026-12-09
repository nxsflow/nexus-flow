---
type: feature
tickets: [NXS-376]
facade: breaking
---
v2's `nxs prime` now prints `factory/GENESIS.md` and the goals in focus, in full or as a pointer, as the role file's `prime` block chooses.

## Problem
A session read GENESIS.md and the owner's goals only when its instructions told it to open them; `nxs prime` did not print them.

## Use
A role file's `prime` block takes `genesis` and `goals`, each `full`, `pointer` or `none`, for example `genesis: full` and `goals: full` for pm and `pointer` for a coder. `nxs prime` then prints two parts after the role block and before the tickets: `genesis` (`{mode, path, text}` with `full`, `{mode, path}` with `pointer`) and `goals` (the same with `source: "goals_md"`, read from `factory/GOALS.md` until `nxs goal list` exists). A missing file prints `text: null` and is not an error. Markdown prints them under "# Genesis" and "# Goals in focus". Any other value makes the whole block invalid (`invalid_prime_block`). A role file without the keys prints what it printed before. On the seam, `PrimeBlock` gains the fields `genesis` and `goals`, of the new type `PrimeMode` (`Full` or `Pointer`), so a struct literal of `PrimeBlock` must name them.
