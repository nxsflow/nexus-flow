---
type: feature
tickets: [NXS-636]
facade: changed
---
manufakt.io can install the default factory into a space it created, and shows each rule's install state (RFC 0013, "The browser package").

## Problem
A space created in the browser started with an empty factory space, since only `nxs factory install` wrote the defaults. `FactoryPart.installState` was always `null`, so a page could not tell a rule nexus-flow shipped from one the team changed.

## Use
`engine.factoryInstall(spaceId)` writes the missing shipped parts into the space's factory space, as `nxs factory install` without `--update` does, and answers `{ parts: { part, state }[] }`. It leaves out the merge gate's workflow, since the browser has no checkout. `FactoryPart.installState` is now `current`, `older_default`, `team` or `retired`. A role no default ships is `team` or `retired`, and GENESIS is `null`. On the seam, `Engine::factory_install_states()` reads the same states without writing.
