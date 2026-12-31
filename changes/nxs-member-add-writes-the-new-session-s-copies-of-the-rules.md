---
type: feature
tickets: [NXS-639]
facade: changed
---
`nxs member add` writes the copies of the rules into the space of the session it adds.

## Problem
A session pm added read its `factory/` files until pm ran `nxs factory copies --refresh`, even when the factory space already held the team's rules.

## Use
When pm adds a session with a role that gets an ad-hoc space, it also writes the session's copies of FACTORY, CONFIG, GENESIS and its role there, as `--refresh` does. The output lists them under `copies.written`.

It writes none while the checkout's `factory/` folder holds a text other than the space's, as `--refresh` refuses. The session is added all the same, and `copies` holds the error, such as `factory_files_differ`, and `run: "nxs factory copies --refresh"`. Run that once `nxs factory import` has brought the space and the files together.

A frame role, such as `developer`, gets no ad-hoc space and prints no `copies`.

On the library seam, `Engine::factory_session_copies(member)` writes the copies of one session that this member added.
