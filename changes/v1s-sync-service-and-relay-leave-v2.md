---
type: internal
tickets: [NXS-195]
facade: none
---
v1's sync engine, background service and sync relay (`nxf-relay`) leave `v2`, with the CI jobs that tested the relay against Postgres and DynamoDB. They keep shipping from `main` until v2 moves there; v2's `nxs` never linked them, and a release built from `v2` packs `nxs` alone.
