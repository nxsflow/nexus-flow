# 2026-11-28 · NEX-111 · show lists contributes_to and mentions, and its Markdown names them

- Decided by: coder on NEX-111, within the owner's answer to NEX-251 (RFC 0002, "Commands, JSON and the seam", #254): relation fields are lists of keys sorted by key, and `show --md` is a title line, the fields as a list, then the body
- Why: `update` writes `contributesTo` and `mentions`, so `show` and everything that prints a ticket read them, as keys in key order, the shape NEX-110 gave `children`; a link to a ticket the local copy does not hold is left out, as `deps` leaves it. `show --md` adds `- Contributes to:` and `- Mentions:` after `- Depends on:`, only when the list is not empty, so the golden Markdown of a ticket without them is unchanged. `mentioned_by` stays empty until NEX-112.
- Instead of: leaving both empty until NEX-112, which would hide what `update` just wrote.
- Topics: tickets, nxs, v2
