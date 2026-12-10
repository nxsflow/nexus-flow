---
type: feature
tickets: [NEX-123]
---
`nxs ticket branch <key>` prints a ticket's branch name: its key and a slug of its title.

## Problem
There was no command that gave a ticket's branch name, so a branch had to be named by hand.

## Use
`nxs ticket branch <key>` prints the ticket's key, a hyphen, and a slug of its title of at most 40 characters, cut on a word boundary, such as `ka.42-tickets-in-nocentraldb`. Latin letters with marks are folded to ASCII (`ö` to `o`, `ß` to `ss`); other letters outside ASCII are left out. JSON prints a record, `{"key": "ka.42", "branch": "ka.42-tickets-in-nocentraldb"}`, with the key as the other ticket commands show it; `--md` prints the name alone, so `git switch -c "$(nxs --md ticket branch ka.42)"` works.
