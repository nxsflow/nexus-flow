---
type: feature
tickets: [NEX-101]
---
pm is paired once into the account of the developer who commissions it, and holds a certificate of the account, never its key.

## Problem
pm could not join the commissioning developer's account.

## Use
`nxs session start --role pm --pairing` starts pm's session, opened for pairing as an agent, and prints `session`, `member` and `pairing_request`. On one of their devices the developer runs `nxs member pair <request>`, which pairs pm into their account and prints `response`. pm runs `nxs session complete-pairing <response>` as the session `NXS_SESSION` names and prints `session`, `member` and its `invitation`, now certified by the account, which the device adds with `nxs member add <invitation> --role pm`. A wrong response fails, and pm stays unpaired. `Engine::session_start_pairing`, `Engine::member_pair` and `Engine::session_complete_pairing` do the same through the library.
