---
type: fixed
---
[en]
`nxs factory install` no longer opens the database, so it works without a key store, such as in a cloud container whose checkout holds `nexus-flow.toml`. Before, it failed there with `no_key_store`. In the library, `Engine::factory_install(repository, update)` takes the repository instead of an open engine.
[de]
`nxs factory install` öffnet die Datenbank nicht mehr und läuft deshalb auch ohne Schlüsselspeicher, etwa in einem Cloud-Container, dessen Checkout `nexus-flow.toml` enthält. Bisher brach es dort mit `no_key_store` ab. In der Bibliothek nimmt `Engine::factory_install(repository, update)` das Repository statt einer geöffneten Engine.
