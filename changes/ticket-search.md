---
type: feature
tickets: [NEX-122]
---
`nxs ticket search <text>` finds the tickets whose texts hold the text.

## Problem
There was no way to find a ticket by the words in its texts.

## Use
`nxs ticket search <text>` finds the tickets whose title, description, design, acceptance criteria or notes hold the text, ignoring case, and prints them as `list` does: the ready and claimed tickets first, then the blocked, the deferred and the closed ones. Deleted and archived tickets are not found. A note or a changed text is found by the next search.
