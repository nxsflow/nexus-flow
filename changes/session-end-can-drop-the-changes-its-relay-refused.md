---
type: feature
tickets: [NXS-477]
facade: breaking
---
`nxs session end --discard-refused` ends a session whose relay refused some of its writes, and a plain `nxs session end` now names each refused change and this way out.

## Problem
Once a relay refused one of a session's writes, `nxs session end` refused to end it, and nothing cleared the refused change. The session could never end; the only way out was to delete its folder by hand.

## Use
`nxs session end` still keeps such a session and fails with `refused`. Its message lists each refused change with its space and the relay's code. The changes stay readable as the session, so write again through a member the relay accepts what is to be kept. Then run `nxs session end --discard-refused`. In a terminal it shows the refused changes and asks; it drops them only when you type `yes`. With `--json` or without a terminal it needs `--yes` as well: `nxs session end --discard-refused --yes --json`. Its JSON lists what it dropped under `dropped`, each with `space`, `change` and `code`. Any other change no relay confirmed still keeps the session.

The seam adds `Engine::session_end_dropping_refused` and `RefusedChange`. `SessionEnded` gains `dropped`, and `SessionError::Refused` gains `listed`, the refused changes one by one.
