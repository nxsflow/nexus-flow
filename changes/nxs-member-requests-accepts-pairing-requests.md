---
type: feature
tickets: [NXS-459]
facade: breaking
---
`nxs member requests` shows the pairing requests waiting in your account's mailbox, from a new
device of yours or a pm session, and in a terminal accepts one with two typed words or declines it.

## Problem
A new device or a pm session that asked to join your account through the relay had no way to be
let in from `nxs`: no command showed the request, and nothing could answer it.

## Use
On a device of your account that syncs through a relay, run `nxs member requests`. It shows each
open request with its kind (`device` or `agent`) and its fingerprint as digits, and asks for two of
the fingerprint words by position: type them from the new device's screen or the session's
conversation, and the member is paired. `nxs member requests --decline` asks which request to
decline instead. Both need a terminal; without one, or with `--json`, the command prints the open
requests as a JSON array of `{kind, fingerprint, posted_at, until}`, and `--decline` fails with
`terminal_required`. A wrong word fails with `validation`, naming its position, and the request
stays open; a request that lapsed meanwhile fails with `pairing_expired`. Apps reach the same
through `Engine::pairing_requests`, whose `Error` gains the variant `PairingRequests`.
