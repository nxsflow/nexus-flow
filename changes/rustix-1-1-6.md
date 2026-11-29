---
type: fixed
---
[en]
`nxs` now links rustix 1.1.6, which fixes RUSTSEC-2026-0486: its extended-attribute functions could mark unwritten memory as initialized when given an empty buffer. `nxs` reads extended attributes only while unpacking archives through the tar crate.
[de]
`nxs` linkt jetzt rustix 1.1.6, das RUSTSEC-2026-0486 behebt: Seine Funktionen für erweiterte Dateiattribute konnten bei einem leeren Puffer nicht geschriebenen Speicher als initialisiert markieren. `nxs` liest erweiterte Attribute nur beim Entpacken von Archiven über das tar-Crate.
