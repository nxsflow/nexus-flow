---
type: feature
tickets: [NXS-403]
---
`nxs sign-in` signs a device in to manufakt.io through the system browser, and `nxs sync` then syncs through manufakt.io's token-gated relay with a relay token from manufakt.io's backend.

## Problem
manufakt.io's relay accepts a connection only with a short-lived relay token, so a device running `nxs` could not sync through it, and `nxs` could not tell whether the person's manufakt.io account already had a NoCentralDB account.

## Use
Run `nxs sign-in` (or `nxs sign-in --stage staging`). It opens the system browser, signs in with PKCE and a loopback redirect, keeps the refresh token in the platform's key store and the access token only in memory, and prints `stage`, `account_identity`, `account` (`created`, `kept`, `same` or `pair`) and `left_behind`. On `pair`, pair the device into the person's account with `nxs device join`. Afterwards `nxs sync` asks the backend for a relay token before each connect; when the sign-in is gone it fails at once with `sign_in_required`, and `nxs sync --status` reports `sign_in: "required"`: run `nxs sign-in` again. Library embedders pass their own relay and admission functions to `Engine::with_relay`.
