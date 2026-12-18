---
type: feature
tickets: [NXS-564]
---
When `nxs sync` sets up sync and the browser joins the account, manufakt.io's page can hand the browser's invitation to `nxs` in the background, so the page and its pairing wait stay open and no second tab is needed where the browser allows the request.

## Problem
To pair the browser, manufakt.io's page had to open `nxs`'s loopback in a new tab with an extra click, because the page itself could not send the invitation to `nxs` on the same machine.

## Use
The browser package has `engine.handOver({ port, state, mac })`, with the values of the connect URL's fragment. It signs the database's invitation, sends it to `http://127.0.0.1:<port>/pair`, and resolves with `{ status, text }` once `nxs` ended the pairing: 200 paired, 400 refused, 502 failed. It rejects with `kind: "loopback-blocked"` when the browser blocks the request or the person denied the "Apps on device" permission (`loopback-network`), and the page then opens the loopback in a new tab as before. `nxs sync` answers the request with CORS for the stage's origin only, and still takes the new tab's hand-off.
