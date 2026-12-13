---
type: feature
tickets: [NXS-467]
---
The docs on nxsflow.com have two more guide pages for v2's `nxs`, on tickets and on goals, in English and German.

## Problem
The guide had only its getting-started page, so a developer learned `nxs ticket` and `nxs goal` from `--help` alone: how keys are formed, why a closed ticket can still block another, and how goals order the ready work were nowhere explained.

## Use
Open the docs on nxsflow.com. The tickets page creates tickets with `nxs ticket create`, links them with `nxs ticket update`, labels, lists and shows them, works one through `claim`, `note` and `work` to a close, and shows that a done ticket unblocks its dependents once a commit on the base branch names its key. The goals page creates a coordination space, adds goals with `nxs goal add`, orders them with `nxs goal edit` and `nxs goal status`, links tickets to them with `nxs ticket ref --serves`, and lists the work in focus with `nxs ticket list --focus` and `nxs ticket next`. Every command on both pages is run against `nxs` in a test, so the output shown is what `nxs` prints.
