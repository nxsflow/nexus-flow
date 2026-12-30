---
type: fix
tickets: [NXS-681]
facade: none
---
nexus-flow now builds on NoCentralDB 0.7.0-beta.5. When the macOS keychain fails, the `no_key_store` error now says whether it was reading, writing or removing the device's keys, and the keychain's status number, so a report carries it. Two commands that write the same database at the same time still wait for each other; with 0.7.0-beta.5 a write also reads what another process wrote first.
