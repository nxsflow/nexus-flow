---
type: fix
tickets: [NXS-696]
introduced: 0.703.0-beta.2
facade: none
---
`nxs session request-pairing` and `nxs sync` now say that you signed in with another manufakt.io account than the one the project uses, and how to go on.

## Symptom
When the account you signed in with was not the one `[sync] account` in `nexus-flow.toml` names, `nxs session request-pairing` said that manufakt.io named another account and told you to compare identities on a device of your account. The setup of `nxs sync` said that the file names another account than the device's. Neither said what to do next, and a person with several manufakt.io accounts could not tell which one the project uses.

## When
You signed in on manufakt.io's page with an account other than the project's, for example a second account of your own, or the setup of `nxs sync` ran in a project that a teammate set up under their account.

## Cause
The texts described the mismatch from the program's side, not the person's.

## Fix
- **`nxs session request-pairing`, when the session's sign-in names another account:** the session keeps that sign-in, so the text says to run `nxs sign-out`, then `nxs session request-pairing` again. On manufakt.io's page, choose "Sign in with another account" and sign in with the project's account before you confirm.
- **`nxs session request-pairing`, when only the page signed another account:** the text says to choose "Sign in with another account" on the page, then run the command again.
- **`nxs sync`, when the sign-in named another account before the device joined one:** the text says to run `nxs sign-out`, then `nxs sync`, and sign in with the project's account on the page. It adds that in a project a teammate set up under their own account, the file rightly names theirs.
- **`nxs sync`, when the device is already in another account:** the text promises no switch, since signing out leaves the device's account as it is. It says the file stays, that this is right in a shared project, and how to make the file name this device's account instead.

The error kinds are unchanged: `forbidden` and `conflict`.
