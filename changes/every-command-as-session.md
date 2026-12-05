---
type: fixed
---
[en]
Every `nxs` command now runs as the session `NXS_SESSION` names, not only `nxs sync` and `nxs session`. A cloud session paired as pm, on a machine with no key store, can run `nxs member list`, `nxs ticket list`, `nxs decision list`, `nxs prime`, `nxs request list` and every other command on its own member, and no longer gets the `no_key_store` error. The session's database is found in the data directory `NXS_DATA_DIR` names. Without `NXS_SESSION`, commands run as the device, as before.
[de]
Jeder `nxs`-Befehl läuft jetzt als die Sitzung, die `NXS_SESSION` nennt, nicht nur `nxs sync` und `nxs session`. Eine als pm gekoppelte Cloud-Sitzung auf einer Maschine ohne Schlüsselspeicher kann `nxs member list`, `nxs ticket list`, `nxs decision list`, `nxs prime`, `nxs request list` und jeden anderen Befehl mit ihrem eigenen Mitglied ausführen und erhält nicht mehr den Fehler `no_key_store`. Die Datenbank der Sitzung liegt im Datenverzeichnis, das `NXS_DATA_DIR` nennt. Ohne `NXS_SESSION` laufen Befehle wie bisher als das Gerät.
