---
type: feature
tickets: [NXS-105]
---
The library offers `Engine::subscribe`: a stream of changes to the whole local database, for a view that redraws.

## Problem
A view built on the library had no way to learn that the local database changed, so it could not redraw when this member wrote or when sync brought a write.

## Use
`Engine::subscribe` yields one `Change { space, origin }` per fold, naming the space that changed and whether it was this member's own write (`Origin::Local`) or one that sync brought (`Origin::Remote`). Writes that arrive before the stream is read again come as one change. It never makes a network request.
