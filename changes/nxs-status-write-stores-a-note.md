---
type: feature
tickets: [NXS-155]
---
`nxs status write <file | ->` stores the repository's status note, checked before it is written, and never edits a note once it is stored.

## Problem
A status note could be drafted but not stored: there was no command that wrote it to the repository space, and nothing checked a note before it was kept.

## Use
Run `nxs status write note.json`, or pipe the JSON in with `nxs status write -`. The JSON has the draft's shape, and the note is stored as one change with its lines and the goals its health was computed from. Before it writes, nxs checks the note:

- the headline and each line are one line of at most 200 characters;
- the day, zone and period are valid;
- each ticket, decision and pull request a line names exists;
- no text holds a known secret pattern (`secret_in_note`);
- only pm, the owner or a developer writes (`status_writer_not_allowed`);
- a health that differs from the computed one says why (`health_override_needs_reason`);
- the space is a repository space (`not_a_repository_space`).

The health is computed again for the note's period, and the repository, the author and the goals are always nxs's own. A note is never edited: to correct one, write a new note whose `corrects` names an earlier note of the same day. A second note of a day is written with a warning.
