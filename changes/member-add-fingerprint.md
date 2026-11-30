---
type: added
---
[en]
`nxs member add <invitation> --role <role> --fingerprint <fingerprint>` adds a device of another developer's account once you have compared that account's fingerprint with them by a second channel. `nxs` computes the fingerprint from the invitation and adds the device only when the two match; without the flag, or when they differ, it refuses with `forbidden`. A device or agent of an account this device already knows needs no fingerprint.
[de]
`nxs member add <invitation> --role <role> --fingerprint <fingerprint>` fügt ein Gerät aus dem Konto eines anderen Entwicklers hinzu, sobald du den Fingerabdruck dieses Kontos über einen zweiten Kanal mit ihm verglichen hast. `nxs` berechnet den Fingerabdruck aus der Einladung und fügt das Gerät nur hinzu, wenn beide übereinstimmen; ohne die Option oder bei Abweichung lehnt es mit `forbidden` ab. Ein Gerät oder Agent eines Kontos, das dieses Gerät schon kennt, braucht keinen Fingerabdruck.
