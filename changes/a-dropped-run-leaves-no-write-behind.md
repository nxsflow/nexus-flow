---
type: internal
tickets: [NXS-381]
---
A run of the move pauses the sync of its databases as they are dropped, so a sync thread that outlives a dropped database writes nothing more into the device's database, and the next write there no longer fails with "database is locked". A stop-gap until NoCentralDB closes a database before `drop` returns (NXS-390).
