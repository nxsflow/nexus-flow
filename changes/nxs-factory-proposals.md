---
type: feature
tickets: [NXS-637]
facade: breaking
---
A change to a rule in the factory space can now be proposed, reviewed and declined, with `nxs factory propose`, `proposals`, `proposal`, `decline` and `withdraw` (RFC 0013).

## Problem
The factory space's rules could be read, but nobody could suggest a change to them: there was no way for an agent to put a better rule in front of a person, nor for a person to turn one down with a reason.

## Use
`nxs factory propose config --file new-config.md --why "The merge rule says too little."` writes an open proposal against the version of CONFIG as it stands, with a key like a ticket's; `--file -` reads standard input, `--ticket <key>` names the ticket it comes from, and `nxs factory propose retire-role:reviewer --why "…"` proposes to retire a role. `nxs factory proposals [--status open]` lists the proposals, `nxs factory proposal <key>` shows one with its diff against the text as it stands, `nxs factory decline <key> --why "…"` turns one down on a person's device, and `nxs factory withdraw <key>` takes back one you made. Accepting a proposal comes in a later release. A proposal's key now shares its tag's counter with the tickets, so ticket numbers skip the numbers proposals took. Library embedders call `Engine::factory_propose`, `factory_proposals`, `factory_proposal`, `factory_decline` and `factory_withdraw`; the seam's `Error` gains the variant `FactoryProposal`.
