---
type: feature
tickets: [NXS-638]
facade: changed
---
`nxs prime` prints within a budget, 64 KiB by default, and can print FACTORY, CONFIG, GENESIS
and the goals as an outline of their headings.

## Problem
A session reads `nxs prime` at its start and after every compaction. A repository's factory with
its decisions easily prints more than 100 KB, which a session pays for every time, while it needs
the rules in full and only finds its way through the rest.

## Use
In a role's `prime` block, `factory`, `config`, `genesis` and `goals` now also take `outline`. An
outline prints the text's headings of levels 1 to 3, each with the first sentence of the
paragraph under it, and then where the full text is: the file, or `nxs factory show <part>`. The
same text always gives the same outline.

`budget` sets the budget in KiB, from 16 to 512; without it, 64. When the output would exceed the
budget, `nxs prime` lowers it step by step:
1. Without `topics`, it cuts the decisions to the newest that fit, and says how many it prints
   under "# Decisions in force" and in `decisions_cut: {shown, of}`.
2. It lowers the goals from `full` to `outline`.
3. It lowers GENESIS from `full` to `outline`, then to `pointer`.
4. It cuts the tickets to their first three.

The usage, the role, FACTORY and CONFIG are never lowered. JSON ends with `budget: {limit, used,
fits, lowered: [{part, from, to}]}`, and Markdown lists every step under "# Budget". When the
rules alone exceed the budget, `fits` is false, and "# Budget" says so.

On the library seam, `PrimeBlock` gains `budget`, `DEFAULT_BUDGET` is 64, and `outline` and
`render_outline` give a text's outline.
