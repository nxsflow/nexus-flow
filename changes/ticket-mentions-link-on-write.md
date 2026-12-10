---
type: feature
tickets: [NEX-112]
---
A ticket key cited in a ticket's text links that ticket when it is written, and `nxs ticket mentioned-by` lists the tickets that mention one.

## Problem
A ticket key cited in a ticket's text stayed plain text, so there was no way to see which tickets mention a ticket.

## Use
A ticket key cited in a ticket's description, design, completion criterion or closing comment, or in a note on it, links that ticket when it is written, if a member of the space holds or held the key's tag. A key that names no ticket yet stays text, and a later write of the same text links it; editing a text never removes a mention. `nxs ticket show` lists `mentions` and `mentioned_by`, and `nxs ticket mentioned-by <key>` lists the tickets that mention one, with `list`'s filters.
