# 2026-12-25 · NXS-635 · GENESIS is written into the repository space and the factory space until the switch

- Decided by: coder on NXS-635
- Why: RFC 0013 moves `genesisText` into the factory space, and says the object in the repository space "stays readable as it is, is never written again" once `nxs genesis copy` and the GENESIS step of `nxs sync` retire, which happens at the switch. Until then those steps still write the copy, so the store's kind table allows `genesisText` in both kinds; refusing it in the repository space now would break the copy before its replacement exists. In a factory space GENESIS is a text, and takes a `factoryChange` in the same change; in the repository space it takes none.
- Instead of: `genesisText` in the factory space only, which refuses the copy that `nxs sync` writes today.
- Topics: spaces, store, genesis, factory
