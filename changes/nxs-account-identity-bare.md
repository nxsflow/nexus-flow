---
type: added
---
[en]
`nxs account identity` prints this device's account identity: `{"account_identity": …}` by default, and with `--md` the 64 lowercase hex digits alone and a newline, so it can go straight into a relay's allowlist (`RELAY_ALLOWED_ACCOUNTS`) without the JSON quotes. A device paired a moment ago prints it before its first sync; a device still waiting to be paired fails with `not_found`. The JSON of `nxs init`, `nxs device pair`, `nxs device join` and `nxs member list` still carries `account_identity`, unchanged. `Engine::account_identity` gives it through the library.
[de]
`nxs account identity` gibt die Kontoidentität dieses Geräts aus: standardmäßig als `{"account_identity": …}`, mit `--md` allein die 64 hexadezimalen Ziffern in Kleinbuchstaben und einen Zeilenumbruch, sodass sie ohne die Anführungszeichen des JSON direkt in die Freigabeliste eines Relays (`RELAY_ALLOWED_ACCOUNTS`) passt. Ein gerade gekoppeltes Gerät gibt sie schon vor seiner ersten Synchronisierung aus; ein Gerät, das noch auf das Koppeln wartet, scheitert mit `not_found`. Das JSON von `nxs init`, `nxs device pair`, `nxs device join` und `nxs member list` enthält `account_identity` weiterhin unverändert. `Engine::account_identity` liefert sie über die Bibliothek.
