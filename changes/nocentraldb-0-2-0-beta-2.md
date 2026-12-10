---
type: feature
tickets: [NXS-277]
---
nexus-flow v2 uses NoCentralDB 0.2.0-beta.2, and the relay must run NoCentralDB 0.2.0-beta.2 as well.

## Problem
nexus-flow v2 was pinned to an earlier NoCentralDB release.

## Use
Run the relay on NoCentralDB 0.2.0-beta.2: nexus-flow's sync sends a wider `keys` request, which the relay must understand.
