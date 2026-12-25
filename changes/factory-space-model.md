---
type: internal
tickets: [NXS-635]
facade: breaking
---
nexus-flow's model gains the factory space of RFC 0013: the space kind `factory`, the collections `factoryText`, `factoryRole`, `factoryChange`, `factoryProposal` and `factoryCopy`, the frame's `spaceFactory` and `spaceCoordination`, and a `version` on GENESIS. The store places each collection in the kind of space the RFC names, refuses the factory's texts, roles and history elsewhere with `not_a_factory_space`, keeps the history write-once, refuses a text written into a factory space without its change record, and refuses every write of `spaceFactory` but its own. No command creates or writes a factory space yet. Library embedders: `SpaceKind`, which the facade re-exports, gains the variant `Factory` and becomes `#[non_exhaustive]`, so a `match` over it needs a wildcard arm; a kind added later is then no breaking change.
