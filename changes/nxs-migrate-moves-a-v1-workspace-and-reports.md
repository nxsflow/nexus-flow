---
type: feature
tickets: [NXS-189]
---
`nxs migrate` moves a repository's v1 workspace into its repository space and prints a report. `--check` shows what the move would do and writes nothing. The library seam gains the same three operations.

## Problem
The move from v1 had no command. A team could not run it, try it without writing anything, or see what it would leave behind, such as parked work, other devices' replicas, v1 workspaces that have not moved, or v1 binaries still installed.

## Use
Run `nxs migrate --check` in the repository first. It writes nothing, and its report gives the counts of what the move would do: ops by outcome, tickets, notes, memories and decision files. The report lists, under `reports`, everything that can hold work stored nowhere else: `parked_work`, `second_working_copy`, `other_replicas`, `dropped`, `late_conflict`, `forgotten_memory`, `unresolved_supersedes`, `v1_workspace_elsewhere`, `v1_binary` and `v1_service`. Then run `nxs migrate` to move. Its report has `state` `complete`, `already_complete` or `caught_up`. The run stores that report, and `--check` prints it again as `checked`. `nxs migrate --from <path to .nxs>` moves a workspace that belongs to no repository, and `nxs migrate --undo` rolls the move back on this replica. The output is JSON by default and Markdown with `--md`. A repository with decision files and no v1 workspace moves them in a run of its own, whose report has `workspace: null`; a later `nxs migrate` moves the files merged since. A refusal prints RFC 0008's code, such as `no_space`, `not_admin`, `nothing_to_migrate`, `v1_unreadable`, `unsupported_plugin`, `run_elsewhere` (a run another device started and has not ended: run `nxs migrate` there) or `decision_file_invalid` (fix the file on the base branch, and `nxs migrate` carries the run on). An embedder calls `Engine::migrate`, `Engine::migrate_check` and `Engine::migrate_undo` with `MigrateOptions { from }`, and gets the same `MigrationReport`.
