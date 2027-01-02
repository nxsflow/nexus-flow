---
type: feature
tickets: [NXS-700]
---
In a terminal, `nxs factory history`, `list`, `proposals` and `proposal` print a screen for a person instead of their Markdown.

## Problem
In a terminal, these commands printed their Markdown: `#` headings, diffs in ```` ```diff ```` fences without colour, member ids with all 64 digits, times in UTC with microseconds, and the first version of a rule as the whole file in additions.

## Use
Run `nxs factory history config` in a terminal. Each change shows its local time to the minute, the member's short id, such as `5e0c…7c`, and the versions it went between. Under that come its reason, its proposal and ticket, and its diff in colour without fences. Added lines are green, removed lines red, and the `+` and `-` stay, so the diff reads without colour too. The first version is one line with its size, such as `first version 70abb1c607f745b7, 5 lines`. `nxs factory list` and `nxs factory proposals` print tables with the same times and ids. `nxs factory proposal <key>` prints its diff against the text as it stands the same way.

`NO_COLOR` turns the colour off, and `-v` shows member ids in full. `--md`, `--json` and output into a pipe or file print the same bytes as before. Control characters in a rule's text, its reason or a proposal are printed as escapes, such as `\u{1b}`, so what another member wrote cannot move the cursor or clear the screen. This applies to `nxs factory show` too.
