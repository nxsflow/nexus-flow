---
type: feature
tickets: [NXS-116]
---
`nxs ticket ref <key> --cites <target>` lets a ticket cite a ticket of another repository space.

## Problem
A ticket could not refer to a ticket of another repository space.

## Use
`nxs ticket ref <key> --cites <target> [--label <text>] [--remove]` adds the reference. The target is `<space id>/<object id>`, or a key that a ticket in another space you hold has. The reference is a `cites` object of its own, and `--remove` deletes it. `nxs` labels a target it holds itself: with the repository's name from the coordination space, or else with the key and title. `nxs ticket show` lists each reference with its state for you: `ok`, `not_accessible` (you hold no copy of that space, so the label stands in for the target) or `missing`. `--serves` is refused until goals can be referenced.
