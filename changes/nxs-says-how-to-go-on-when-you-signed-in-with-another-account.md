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
`nxs session request-pairing` says you signed in with another account than the project's, and tells you to choose "Sign in with another account" on manufakt.io's page and run the command again. `nxs sync` says the same, adds that in a project a teammate set up under their own account this is how it should be, and keeps the hint to replace `[sync] account` when the file should name your account. The error kinds are unchanged: `forbidden` and `conflict`.
