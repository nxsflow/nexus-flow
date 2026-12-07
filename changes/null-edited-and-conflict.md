---
type: breaking
tickets: [NXS-146]
---
The goal commands print `conflict: null` and the decision commands `edited: null` instead of `false`.

## Problem
`false` claimed there were no concurrent writes or edits, but nexus-flow cannot detect them until NoCentralDB can inspect a space.

## Use
Read `conflict: null` from the goal commands and `edited: null` from the decision commands as "not known": nexus-flow no longer claims there were none.

## Migration
A JSON reader of the goal commands' `conflict` and the decision commands' `edited` must now accept `null` where it read `false`, and treat it as "not known", not as "none".
