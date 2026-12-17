---
type: feature
tickets: [NXS-563]
---
`nxs sync`'s setup is driven with the arrow keys and tells each step on one line, and
`nxs sync --stage <stage>` now also sets up sync without a terminal.

## Problem
The setup's menu asked for a digit and Enter, the browser opened only after another Enter, and the
connect URL was printed in a block that read like an error. Without a terminal, `nxs sync --stage`
refused to run at all, so an IDE's console or a pipe had no way in.

## Use
Run `nxs sync` in a terminal. Up and down move through staging.manufakt.io, manufakt.io and "Your
own URL", Enter takes the selected one, and Esc cancels with nothing written. An entry your build
does not offer stays visible, greyed, and Enter on it says why. The browser then opens at once;
press `c` for the link when the browser is on another machine, and the link is shown on its own
when no browser opens. Each step is one line:

```
✓ Sync through manufakt.io staging
→ Opened app.staging.manufakt.io in your browser
  No browser here? Press c for the link.
✓ Signed in as you@example.com
✓ Your browser is a device of your account
✓ In sync with wss://sync.staging.manufakt.io/
```

A spinner shows while a step waits. Without a terminal, `nxs sync --stage staging` runs the same
setup and writes each line to stderr once its step ends; it fails with `terminal_required` only
when no browser can be opened. `nxs sync` without a terminal and without `--stage` still fails with
`validation`, and its message now names `--stage`. Esc in the menu exits with code 130 and prints
no JSON.
