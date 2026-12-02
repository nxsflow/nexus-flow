---
type: changed
---
[en]
When `nxs init` finds no key store, as in a cloud container, its `no_key_store` error now says what to do instead: a container is never a device, so run `nxs init` on your own device, then `nxs session start --role pm --pairing` in the session, `nxs member pair <request>` on the device, and `nxs session complete-pairing <response>` in the session.
[de]
Findet `nxs init` keinen Schlüsselspeicher, etwa in einem Cloud-Container, sagt sein Fehler `no_key_store` jetzt, was stattdessen zu tun ist: Ein Container ist nie ein Gerät, also `nxs init` auf dem eigenen Gerät ausführen, dann `nxs session start --role pm --pairing` in der Sitzung, `nxs member pair <request>` auf dem Gerät und `nxs session complete-pairing <response>` in der Sitzung.
