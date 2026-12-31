---
type: fix
tickets: [NXS-695]
introduced: 0.703.0-beta.2
facade: none
---
A pm session that is not paired yet is now told to run `nxs session request-pairing` when a command finds no space to read, instead of `nxs sync` or `nxs init`.

## Symptom
In a pm session started with `nxs session start --role pm --pairing` and not paired yet, `nxs prime` and other commands failed with `no_workspace` ("run nxs sync at the repository's root … or nxs init") or with `validation` ("this device does not hold the space … yet; sync it with nxs sync first"). Neither step helps before the pairing.

## When
A command ran as pm's session before its pairing completed: in a checkout without `nexus-flow.toml`, or in one whose `nexus-flow.toml` names a space the session does not hold yet.

## Cause
The errors were written for a person's device, which can sync or initialise at once; a session that holds no account yet cannot.

## Fix
In a pm session that is not paired yet, both errors keep their codes and say that the session is not paired yet, to run `nxs session request-pairing` to join the person's account, and then `nxs sync`. On a person's device, in a role session and in a paired pm session the texts stay as they were.
