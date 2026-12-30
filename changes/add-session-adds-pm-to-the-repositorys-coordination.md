---
type: feature
tickets: [NXS-659]
facade: breaking
---
manufakt.io's page can add a pm session to the repository's coordination space in the same accept as the repository space, so pm posts to the owner's board with no `nxs member add` in a terminal of the person's device.

## Problem
A pm paired through the page joined the repository space alone. Before pm could post to the owner's board, the owner had to run `nxs member add <invitation> --role pm` on a device, so that pm also joined the coordination with a tag.

## Use
- `engine.addSession(request, answers, { spaceId, role: "pm", sessionName, coordination })` takes the repository's coordination space as the new option `coordination`. The same accept adds the session there as writer, with its `pm` role record and the same tag as in the repository space, and to the coordination's factory space as reader, as `nxs member add --role pm` does. The returned `spaces` list both, after the repository's spaces. Without the option nothing changes.
- A `coordination` that is no coordination space rejects with `not-a-coordination-space` and the code `not_a_coordination_space`, before anything is answered, so the request stays open. One that is no space id is `invalid`. The rejection of every pairing call now carries `code` when its refusal has one.
- The coordination and the repository space get the session's tag even while the page's database holds them without having opened them; before, a repository space that was not open got a record without a tag.

On the seam, `Engine` gains `add_session_with`, which takes the coordination, and `PairingError` the variant `NotACoordination`, so a `match` on it must name it or end with `_`. `MemberError` gains `NotACoordination`, which `nxs` reports as `not_a_coordination_space`. The browser package's `Rejection` gains the field `code`.
