---
type: feature
tickets: [NXS-607]
facade: changed
---
The browser package gains the first calls manufakt.io's one page for a cloud session needs: it signs the person's account for the session, finds or creates the repository space of the session's project, and cleans up a pairing database it no longer needs.

## Problem
A Claude Code cloud session that starts a project is on none of the person's computers, so there is no checkout and no `nxs` to create the project's space or tell the session which account to join. The page that lets the session in had no way to do either from the browser.

## Use
All of these are in `@nexus-flow/browser`:

- `signSessionAccount(key, { identity, member, code })` resolves with `{ id, sig }`, base64url without padding. The page sends them to its backend with the account's identity. `key` is the session link's key, which the page sends nowhere.
- `engine.findRepositorySpaces({ host, org, repo })` resolves with `{ own, others }`, each a list of `HeldSpace` with the repository spaces of that origin, compared by its key. `own` holds the account's own spaces and `others` a teammate's. It reads what the database holds, so call `sync()` first.
- `engine.createRepositorySpace({ host, org, repo })` creates the repository space under the account. It writes the space's kind marker, the origin, the browser's `owner` role record and the records of the account's other devices, and resolves with the space as a `HeldSpace`.
- `discardPairing(engine)` withdraws the open request of a database that waits to be paired, closes the database and deletes it with its keys. It never deletes an account's database.

New rejection kinds: `origin-invalid` for a repository that does not cut into an origin or names a loopback host, and `space-of-other-account` when the only space of that origin is a teammate's. Library embedders get `Engine::repository_spaces` and `Engine::create_repository_space`.
