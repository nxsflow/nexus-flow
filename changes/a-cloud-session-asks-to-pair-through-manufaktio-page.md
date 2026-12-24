---
type: breaking
tickets: [NXS-606]
facade: changed
---
`nxs session request-pairing` now pairs a pm session through manufakt.io's session page: it
prints the link the person opens and joins the account the page signs for it, also when the
repository's `nexus-flow.toml` names no account.

## Problem
A pm session in a cloud container could join the person's account only when `nexus-flow.toml`
already named that account in `[sync] account`. A project on none of the person's computers has
no such file, so the session had no way in.

## Use
In a checkout whose remote `origin` is on a forge, start pm's session with `nxs session start
--role pm --pairing`; this now works without a `nexus-flow.toml`, in a project that has no space
yet. Then run `nxs session request-pairing` as that session (`NXS_SESSION`). The first JSON line is `{"state": "open", "pair_url": …}`; show the
person the link, and only in the session's own conversation with them. A session without a
sign-in also asks for a device code at the stage `nexus-flow.toml` names (else `prod`): the line
then carries `user_code`, and `{"state": "signed_in"}` follows once the person lets the session
in on the page. The session waits for the account the page signed for it and posts its request to
that account only. It then prints `waiting` with `account_identity`, `challenged` with the two
words the person types on the page, and `paired` with `member` and `spaces`, the spaces the page
added the session to once they have reached it. If none has reached it in time, `spaces` is empty and
`next` says that the next `nxs sync` brings them; the pairing holds all the same. If the relay does not yet
hold the account's pairing mailbox when the session posts, because the person's browser has not
reached it yet, the session prints `{"state": "mailbox_awaited"}` once and asks again until the run
ends; only then does it fail with `not_found`, as before. A checkout without an
origin on a forge fails with `validation` before any link. If no account is signed in time, it
fails with `timeout` and posts nothing. With `[sync] account` in `nexus-flow.toml`, the request
is posted to that account at once and the link is printed too, so the person can accept either on
the page or with `nxs member requests` as before; if the page signs another account, the request
is withdrawn and the command fails with `forbidden`. A checkout without an origin on a forge now
fails with `validation` in both cases.

## Migration
A pm session that pairs with `[sync] account` in a checkout without a remote `origin` on a forge
now stops with `validation`: add the remote (`git remote add origin <url>`) and run the command
again. A script that reads its JSON lines sees the `open` line first, and `waiting` now also
carries `account_identity`.
