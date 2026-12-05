---
type: fixed
security: true
facade: none
---
[en]
Security: `nxs` and the server now build against url 2.5.9 and curve25519-dalek 5.1.0, which fix RUSTSEC-2026-0592 (a stack overflow in `Url::origin()` on nested `blob:` URLs) and RUSTSEC-2026-0620 (wrong results from AVX-512 scalar multiplication). The agent sidecar now ships cross-spawn 7.1.2, which fixes GHSA-ghv9-86vm-4v8m (command injection on Windows when spawning batch files). pin-project-lite moves off the yanked 0.2.17 to 0.2.19. Nothing changes in behaviour.
[de]
Sicherheit: `nxs` und der Server werden jetzt mit url 2.5.9 und curve25519-dalek 5.1.0 gebaut; das behebt RUSTSEC-2026-0592 (Stapelüberlauf in `Url::origin()` bei verschachtelten `blob:`-URLs) und RUSTSEC-2026-0620 (falsche Ergebnisse der AVX-512-Skalarmultiplikation). Der Agent-Sidecar bringt jetzt cross-spawn 7.1.2 mit; das behebt GHSA-ghv9-86vm-4v8m (Befehlsinjektion unter Windows beim Starten von Batch-Dateien). pin-project-lite wechselt von der zurückgezogenen 0.2.17 auf 0.2.19. Am Verhalten ändert sich nichts.
