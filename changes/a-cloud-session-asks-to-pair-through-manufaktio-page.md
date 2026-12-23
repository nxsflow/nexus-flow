---
type: feature
tickets: [NXS-606]
facade: changed
---
`nxs session request-pairing` now pairs a pm session through manufakt.io's session page when the
repository's `nexus-flow.toml` names no account: it prints the link the person opens and joins
the account the page signs for it.

## Problem
A pm session in a cloud container could join the person's account only when `nexus-flow.toml`
already named that account in `[sync] account`. A project on none of the person's computers has
no such file, so the session had no way in.

## Use
Run `nxs session request-pairing` as pm's session (`NXS_SESSION`) in a checkout whose remote
`origin` is on a forge. The first JSON line is `{"state": "open", "pair_url": …}`; show the
person the link, and only in the session's own conversation with them. A session without a
sign-in also asks for a device code at the stage `nexus-flow.toml` names (else `prod`): the line
then carries `user_code`, and `{"state": "signed_in"}` follows once the person lets the session
in on the page. The session waits for the account the page signed for it and posts its request to
that account only. It then prints `waiting` with `account_identity`, `challenged` with the two
words the person types on the page, and `paired` with `member` and `spaces`. A checkout without an
origin on a forge fails with `validation` before any link. If no account is signed in time, it
fails with `timeout` and posts nothing. With `[sync] account` in `nexus-flow.toml`, the command
works as before.
