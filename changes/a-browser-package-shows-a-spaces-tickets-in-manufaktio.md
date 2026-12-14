---
type: feature
tickets: [NXS-398]
facade: breaking
---
A new browser package, `nexus-flow-browser`, lets manufakt.io's web app show a space's tickets, read-only: it opens a member database in memory in a Dedicated Worker, is added to the space from the person's device, and syncs through manufakt.io's relay.

## Problem
manufakt.io could not show a repository's tickets in the browser: the seam opened a database only from a data directory on disk, with keys in the platform's key store, and had no package a web page could load.

## Use
Build the package with `wasm-pack build crates/browser --target web` and load it in a Dedicated Worker. `openInMemory()` opens a database in memory with a fresh identity, whose keys stay in memory and go with it. `invitation()` gives `{ invitation, fingerprint }`; on their device the person runs `nxs member add <invitation> --role app --fingerprint <fingerprint>`. `sync({ spaceId, relayUrl, relayToken })` waits for that membership, then until the space is caught up; `relayToken()` is called before each connection, and its token goes into the relay URL as `access_token`. `tickets(spaceId)` answers `{ projects, unassigned }`: each epic with its tickets, and the tickets of no epic, each with `id`, `key`, `title`, `status`, `resolution` and a `state` such as `ready`, `blocked`, `in_progress`, `done` or `canceled`. `onChange(listener)` calls the listener after a sync that changed the tickets and returns the function that unsubscribes it; `close()` closes the database. A failure rejects with `{ kind, message }`, where `kind` is `pairing-refused`, `relay` or `other`. Library embedders get the same through `Engine::open_in_memory`, `Engine::invitation` and `Engine::caught_up`; `Error` has a new variant, `Error::CaughtUp`.
