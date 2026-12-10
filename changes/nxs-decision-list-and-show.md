---
type: feature
tickets: [NEX-129]
---
`nxs decision list` prints the index of the decisions, and `nxs decision show` prints one decision in full.

## Problem
There was no command to read the recorded decisions, neither as an index nor one in full.

## Use
`nxs decision list` prints the index of the decisions, oldest first, one line each ending with the key `nxs decision show` takes; `--full` prints them in full, and `--current`, `--ticket`, `--topic` and `--since` select them. `nxs decision show <handle or id>` prints one decision in full and refuses a handle two decisions share, naming their object ids. `nxs decision add` now prints the decision's derived `on_main`.
