---
type: added
---
[en]
A session's member has a relay of its own. `NXS_SESSION=<session> nxs sync --relay <url>` sets the relay of that session's member, in its session folder, and syncs it; `nxs sync` and `nxs sync --status` with `NXS_SESSION` set run as the session and never open or create the device's database, so a cloud session paired as pm can sync. A session without a relay of its own still refuses `nxs sync`, naming `--relay`, and a session that is not running is named in the error. The library offers `set_session_relay` and `set_relay_from_env`, and `Engine::sync_status` now reads `NXS_SESSION`, as `Engine::open` does.
[de]
Das Mitglied einer Sitzung hat ein eigenes Relay. `NXS_SESSION=<sitzung> nxs sync --relay <url>` setzt das Relay des Mitglieds dieser Sitzung, in ihrem Sitzungsordner, und synchronisiert es; `nxs sync` und `nxs sync --status` laufen bei gesetztem `NXS_SESSION` als die Sitzung und öffnen oder erzeugen nie die Datenbank des Geräts, sodass eine als pm gekoppelte Cloud-Sitzung synchronisieren kann. Eine Sitzung ohne eigenes Relay lehnt `nxs sync` weiter ab und nennt `--relay`, und eine Sitzung, die nicht läuft, wird im Fehler genannt. Die Bibliothek bietet `set_session_relay` und `set_relay_from_env`, und `Engine::sync_status` liest jetzt `NXS_SESSION`, wie `Engine::open` es tut.
