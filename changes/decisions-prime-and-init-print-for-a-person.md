---
type: feature
tickets: [NXS-332]
---
In a terminal, v2's decision commands, `nxs prime` and `nxs init` print their output laid out for a person to read. JSON and `--md` are unchanged.

## Problem
In a terminal, these commands did not lay out their output for a person: the decisions had no readable list, and `nxs init` gave no checklist of what it set up or what to do next.

## Use
In a terminal, `nxs decision list` and `nxs prime` print the decisions in force as a list with each title wrapped and the handle `show` takes below it, superseded decisions in a group of their own. `nxs decision show` prints a decision as a page. `nxs decision add` prints `✓ Recorded <handle>`. `nxs init` prints a checklist of what it set up with the next step for each part, and `nxs factory install` and `nxs genesis create` print their lines of that checklist. JSON and `--md` are unchanged.
