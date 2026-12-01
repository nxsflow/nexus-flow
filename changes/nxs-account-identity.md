---
type: added
---
[en]
`nxs init`, `nxs device pair`, `nxs device join` and `nxs member list` print `account_identity`: the account's identity, 64 lowercase hex digits, which a NoCentralDB relay's allowlist (`RELAY_ALLOWED_ACCOUNTS`) admits the account by. The first device of an account reads it from `nxs init`, so a team can deploy a relay of its own. It is `null` while a device waits to be paired, and on `nxs member list` it is given only on the rows of this device's own account, `null` on another's. `init_with`, `Engine::device_pair`, `Engine::device_join_complete` and `Engine::members` report it through the library.
[de]
`nxs init`, `nxs device pair`, `nxs device join` und `nxs member list` geben `account_identity` aus: die Identität des Kontos, 64 hexadezimale Ziffern in Kleinbuchstaben, über die die Freigabeliste eines NoCentralDB-Relays (`RELAY_ALLOWED_ACCOUNTS`) das Konto zulässt. Das erste Gerät eines Kontos liest sie aus `nxs init`, sodass ein Team ein eigenes Relay betreiben kann. Sie ist `null`, solange ein Gerät auf das Koppeln wartet, und `nxs member list` nennt sie nur in den Zeilen des eigenen Kontos dieses Geräts, `null` bei einem anderen. `init_with`, `Engine::device_pair`, `Engine::device_join_complete` und `Engine::members` liefern sie über die Bibliothek.
