---
type: feature
tickets: [6j6v.b8tj]
facade: breaking
---
A channel can now declare `engine: v2` to run its commissions on the new run engine, which is being built and is not ready for general use.

## Problem
A channel's commissions could only run on the old engine; there was no way to send work to the new run engine.

## Use
Declare `engine: v2` on the channel. `nxc send --to <channel>` from the terminal opens such a run and prints its thread id at once; nothing is posted into the thread until the background service picks the run up, and the receipt says when no service attends the workspace. Its `await` block tells you to poll `nxc status --thread <id> --json` until `open` is 0.

A persona cannot commission a channel on the new engine yet: `nxc list` leaves such channels out of a persona's directory, and a persona's send to one is refused with what to do instead. A session that the new engine started cannot send at all, and asks for what it needs with `nxc reply --escalate`.

For a host embedding `nexus-chat`: `SendToReceipt::message_id` is now `Option<String>` (`None` only for a channel on the new engine; every other send fills it as before), `awaiting::DoneWhen` and `awaiting::StoppedWhen` become enums whose `Thread` variant is the old shape, `Await` gains `answer_in`, `ChannelDecl` gains `engine`, and `model::Refs` gains `run_key`. The JSON of every existing receipt is unchanged.
