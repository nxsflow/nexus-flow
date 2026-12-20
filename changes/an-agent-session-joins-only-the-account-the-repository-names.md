---
type: breaking
tickets: [NXS-575]
facade: breaking
---
An agent session now joins only the account the repository's committed `nexus-flow.toml` names, and the person confirms that account once per session on their own device with `nxs account confirm-session`.

## Problem
`nxs session request-pairing` took the person's account from the sign-in, so the session trusted manufakt.io's backend to name the right account, and nothing showed the person which account a cloud session had joined.

## Use
The owner writes the account into `nexus-flow.toml` and commits it:

```toml
[sync]
account = "<the identity nxs account identity prints on a device of your account>"
```

`nxs session request-pairing` seals its request to that account only. Once paired it prints a third line, `confirm`, with the account's 32 fingerprint words, numbered. On a device of the account, the person runs `nxs account confirm-session` in a terminal and types the session's words at the three positions it asks for. A match prints `confirmed`; a mismatch is `account_not_confirmed` and says to stop the session and remove it from the account with `nxs member remove`.

## Migration
Before an agent session pairs through the relay, add `[sync] account` to `nexus-flow.toml` and commit it. Without it, `nxs session request-pairing` is refused with `validation`; when the sign-in names another account than the file, it is refused with `forbidden`. In both cases nothing is posted. For library users, `Problem` gains the variant `NotAnIdentity`, and `repository_account` reads the committed account.
