# The first alpha on main does not wait for reading notes or for request copies

- Date: 2026-12-08
- Ticket: NXS-362
- Decided by: the owner ("ja", asked by pm)

## Decision

0.700.0-alpha.1 may go to main without these:

- reading notes (`nxs status list`, `show`, `waiting`: NXS-156);
- request copies in a role session's ad-hoc space (NXS-165, NXS-166).

NXS-194 no longer waits for NXS-156 or NXS-166. The move to main waits only for:

- the migration (NXS-187, NXS-188, NXS-189);
- the release mechanics (NXS-356, NXS-357, NXS-358);
- the crate changes NXS-194, NXS-195 and NXS-354.

Reading notes and request copies follow in later alphas.

## Why

Neither feature is a precondition for the cut-over. Waiting for them would add about four tickets in series before v2 reaches main.

## Consequence until NXS-165 lands

A role session that cannot see the request its ticket names reads that ticket as blocked (NXS-314). This holds even where the ticket serves the request. pm hands such tickets out knowing this.
