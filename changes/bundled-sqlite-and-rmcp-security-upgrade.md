---
type: security
tickets: [6j6v.fqtz]
facade: breaking
---
The SQLite that `nxs` and `nxf-relay` bundle is now 3.54 (rusqlite 0.41, libsqlite3-sys 0.39), which fixes RUSTSEC-2026-0459 (CVE-2026-119375) in the bundled C library, and `nxs mcp serve` now runs on rmcp 3.9, which fixes RUSTSEC-2026-0462. Nothing changes in how a workspace database is opened or written (WAL, busy timeout, pragmas). Over MCP, a host that asks for a protocol version it knows still gets that version; a host that asks for one the server does not know gets 2025-11-25, the newest version with an `initialize` handshake, as before. For embedding apps: `nexus-chat` and `nexus-memory` expose `rusqlite` types in public signatures (`ChatStore::connection` and `MemoryStore::connection` return a `&rusqlite::Connection`; `ChatStore::open`, `MemoryStore::open` and others return `rusqlite::Result`), so an app that names those types, or links its own `libsqlite3-sys`, must move to rusqlite 0.41 / libsqlite3-sys 0.39 with this release.
