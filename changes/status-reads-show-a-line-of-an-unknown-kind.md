---
type: breaking
tickets: [NXS-454]
facade: breaking
---
`nxs status show`, `list` and `write` now print a note's lines of a kind this version does not know, the kind a later version of nexus-flow adds, instead of leaving them out.

## Problem
A note written by a later version can hold a line of a kind this version does not know. `nxs status show` and `list` left such a line out, so a reader on an older version missed part of the note.

## Use
Such a line prints after the five known kinds with `"kind": null`, and its position, text and target as stored. With `--md` it comes last, under `## Of a kind this version does not know`. The kind's name reads as `null` because the database cannot yet give an older version a kind its model does not declare. `nxs status waiting` and `nxs status list --index` never count such a line as waiting.

For the library: `ItemKind` gains `Unknown(Option<String>)` and is no longer `Copy`, `ItemKind::as_str` becomes `ItemKind::name`, which returns `Option<&str>`, and `Engine::status_write` refuses an `Unknown` line with `StatusError::UnknownKind` (`unknown_kind`).

## Migration
Code that matches on `ItemKind` needs an arm for `Unknown`. Code that copies an `ItemKind` clones it, and code that called `as_str()` calls `name()` and handles `None`. Nothing changes for `nxs` users.
