---
type: feature
tickets: [NXS-338]
---
`nxs init` writes one line into `AGENTS.md` at the repository's root that asks every session to run `nxs prime` at its start and after every context compaction, and to read its whole output.

## Problem
Nothing in a repository told a session to run `nxs prime`, so a session could start, or go on after a context compaction, without it.

## Use
`nxs init` appends the line only when no line of `AGENTS.md` is that line yet, creates `AGENTS.md` when there is none, changes nothing else in the file and leaves v1's managed block as it is. It also appends `@AGENTS.md` to `CLAUDE.md`, so Claude Code reads `AGENTS.md`, or creates `CLAUDE.md` with that line. The output names what it did: `agents_md` is `added` or `present`, `claude_md` is `added`, `created` or `present`. Run again, `nxs init` changes neither file.
