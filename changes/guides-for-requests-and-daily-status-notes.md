---
type: feature
tickets: [NXS-469]
---
The docs on nxsflow.com have two more guide pages for v2's `nxs`, in English and German: requests across repositories, and daily status notes.

## Problem
Asking another repository for work with `nxs request`, and writing and reading the daily note with `nxs status`, were described only in `--help` and the RFCs, so a developer had to work out the order of the commands and what each prints on their own.

## Use
Open the docs on nxsflow.com. "Requests across repositories" groups two repositories with `nxs space create-coordination` and `join-coordination`, asks for work with `nxs request create`, links a waiting ticket, and takes the request through `accept`, `link`, `done`, `reopen` and `decline` on the other side. "Daily status notes" gathers a note with `nxs status draft`, stores it with `nxs status write`, reads it with `list` and `show`, shows what waits for the owner with `nxs status waiting`, corrects a note, and explains the line of a kind this version does not know (`"kind": null`). Every command on both pages is run against `nxs` in a test.
