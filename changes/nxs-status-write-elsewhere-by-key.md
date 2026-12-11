---
type: feature
tickets: [NXS-373]
facade: changed
---
`nxs status write` resolves a line about a request, a goal or another repository's ticket by its key.

## Problem
A line about something in another space, such as a ticket of a sibling repository or a goal of the coordination space, had to name that space's id and the object's id, which a writer rarely has at hand.

## Use
Give the target its kind and key and leave out the space: `{ "kind": "remote_ticket", "label": "cb.12" }`, or `{ "kind": "goal", "id": "cb.3" }`. nxs looks the key up in every space you hold other than this repository's and writes the line with that space, the object's id, and the key and title as its label. A key that more than one object holds is refused with `ambiguous_key`, listing each as `<space id>/<object id>` so you can name the one you mean; a key no space you hold resolves is refused with `not_found`. On the library seam, `NewTarget::ElsewhereKey { kind, key }` does the same.
